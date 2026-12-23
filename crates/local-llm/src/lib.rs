//! Runs a small GGUF model in-process with llama.cpp (architecture PRD 4.14).
//! No local port and no network. The model is loaded for one job and freed
//! when `LocalLlm` is dropped.

use anyhow::{anyhow, bail, ensure, Context, Result};
use llama_cpp_2::context::params::{KvCacheType, LlamaContextParams};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::data::LlamaTokenData;
use llama_cpp_2::token::data_array::LlamaTokenDataArray;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::{json_schema_to_grammar, send_logs_to_tracing, LogOptions};
use mra_core::local_minutes::{LocalModel, LocalRequest};
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

pub const CONTEXT: u32 = 4_096;
const BATCH: usize = 512;

/// Whether this processor can run the bundled llama.cpp, which is built with
/// AVX2 on x86. Calling it without AVX2 would crash the app.
pub fn cpu_supported() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("fma")
            && std::is_x86_feature_detected!("f16c")
            && std::is_x86_feature_detected!("bmi2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    true
}

fn backend() -> Result<&'static LlamaBackend> {
    static B: OnceLock<Option<LlamaBackend>> = OnceLock::new();
    B.get_or_init(|| {
        send_logs_to_tracing(LogOptions::default().with_logs_enabled(false));
        LlamaBackend::init().ok()
    })
    .as_ref()
    .ok_or_else(|| anyhow!("llama.cpp did not start"))
}

pub struct LocalLlm {
    model: LlamaModel,
    threads: i32,
    cancel: Arc<AtomicBool>,
}

impl LocalLlm {
    /// Setting `cancel` stops a running answer within one token.
    pub fn load(path: &Path, threads: i32, cancel: Arc<AtomicBool>) -> Result<Self> {
        ensure!(cpu_supported(), "this processor lacks AVX2, which the local model needs");
        ensure!(path.is_file(), "local model file missing");
        let c = cancel.clone();
        let params = LlamaModelParams::default().with_progress_callback(move |_| !c.load(Ordering::Relaxed));
        let model = LlamaModel::load_from_file(backend()?, path, &params).context("load local model")?;
        Ok(Self { model, threads, cancel })
    }

    /// ChatML prompt with thinking switched off. Only the markers are parsed as
    /// special tokens, so transcript text cannot close or open a turn.
    fn prompt(&self, system: &str, user: &str) -> Vec<LlamaToken> {
        let v = self.model.vocab();
        let mut t = Vec::new();
        for (text, special) in [
            ("<|im_start|>system\n", true),
            (system, false),
            ("<|im_end|>\n<|im_start|>user\n", true),
            (user, false),
            ("<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n", true),
        ] {
            t.extend(v.tokenize(text.as_bytes(), false, special));
        }
        t
    }

    fn stopped(&self) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            bail!("cancelled");
        }
        Ok(())
    }
}

impl LocalModel for LocalLlm {
    fn generate(&mut self, req: &LocalRequest) -> Result<String> {
        self.stopped()?;
        let tokens = self.prompt(req.system, req.user);
        ensure!(tokens.len() + req.max_tokens < CONTEXT as usize, "prompt too long: {} tokens", tokens.len());
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT))
            .with_n_batch(BATCH as u32)
            .with_n_ubatch(BATCH as u32)
            .with_n_threads(self.threads)
            .with_n_threads_batch(self.threads)
            .with_type_k(KvCacheType::Q8_0)
            .with_type_v(KvCacheType::Q8_0);
        let mut ctx = self.model.new_context(backend()?, params).context("local model context")?;
        let started = std::time::Instant::now();
        let mut batch = LlamaBatch::new(BATCH, 1);
        for (n, part) in tokens.chunks(BATCH).enumerate() {
            self.stopped()?;
            batch.clear();
            for (i, t) in part.iter().enumerate() {
                let pos = n * BATCH + i;
                batch.add(*t, pos as i32, &[0], pos + 1 == tokens.len())?;
            }
            ctx.decode(&mut batch).context("read prompt")?;
        }
        let read_s = started.elapsed().as_secs_f32();

        let mut grammar = match req.schema {
            Some(s) => {
                let g = json_schema_to_grammar(s).map_err(|e| anyhow!("schema: {e}"))?;
                Some(LlamaSampler::grammar(&self.model, &g, "root").map_err(|e| anyhow!("grammar: {e}"))?)
            }
            None => None,
        };
        // Low temperature for faithful notes; the fixed seed makes runs repeatable.
        let mut chain = LlamaSampler::chain_simple([
            LlamaSampler::penalties(self.model.vocab().n_tokens(), 64, 1.05, 0.0, 0.0),
            LlamaSampler::top_k(20),
            LlamaSampler::top_p(0.8, 1),
            LlamaSampler::temp(0.3),
            LlamaSampler::dist(42),
        ]);
        let vocab = self.model.vocab();
        let mut out: Vec<u8> = Vec::new();
        let mut made = 0;
        let mut last = batch.n_tokens() - 1;
        while made < req.max_tokens {
            self.stopped()?;
            let token = pick(&ctx, last, &mut chain, grammar.as_mut())?;
            if vocab.is_eog(token) {
                break;
            }
            chain.accept(token);
            if let Some(g) = grammar.as_mut() {
                g.accept(token);
            }
            out.extend(vocab.token_to_piece(token, false, None));
            batch.clear();
            batch.add(token, (tokens.len() + made) as i32, &[0], true)?;
            ctx.decode(&mut batch).context("write answer")?;
            last = 0;
            made += 1;
        }
        tracing::info!(prompt = tokens.len(), read_s, answer = made, total_s = started.elapsed().as_secs_f32(), "local model");
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

/// Samples the next token. Testing the whole vocabulary against the grammar is
/// slow, so the sampled token is tested first and the rest only if it fails.
fn pick(
    ctx: &llama_cpp_2::context::LlamaContext,
    at: i32,
    chain: &mut LlamaSampler,
    grammar: Option<&mut LlamaSampler>,
) -> Result<LlamaToken> {
    let mut all = ctx.token_data_array_ith(at);
    all.apply_sampler(chain);
    let token = all.selected_token().ok_or_else(|| anyhow!("no token selected"))?;
    let Some(g) = grammar else { return Ok(token) };
    let mut one = LlamaTokenDataArray::new(vec![LlamaTokenData::new(token, 1.0, 0.0)], false);
    one.apply_sampler(g);
    if one.data[0].logit().is_finite() {
        return Ok(token);
    }
    let mut all = ctx.token_data_array_ith(at);
    all.apply_sampler(g);
    all.apply_sampler(chain);
    all.selected_token().ok_or_else(|| anyhow!("no token fits the schema"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_model_is_an_error_not_a_crash() {
        let e = LocalLlm::load(Path::new("/nonexistent.gguf"), 1, Default::default());
        assert!(e.is_err());
    }

    #[test]
    fn llama_cpp_is_linked_and_converts_schemas() {
        backend().unwrap();
        let g = json_schema_to_grammar(mra_core::local_minutes::MAP_SCHEMA).unwrap();
        assert!(g.contains("root ::=") && g.contains("action-items"));
    }
}

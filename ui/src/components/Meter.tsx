export default function Meter({ label, db }: { label: string; db: number }) {
  const w = Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
  return (
    <div className="row small">
      <span style={{ width: 70 }}>{label}</span>
      <div className="meter" role="meter" aria-label={label} aria-valuemin={-60} aria-valuemax={0} aria-valuenow={Math.round(db)}>
        <div style={{ width: `${w}%` }} />
      </div>
    </div>
  );
}

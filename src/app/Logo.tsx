// The app icon (icon.svg) in the chosen highlight colour.
export const Logo = ({ className = 'size-7' }: { className?: string }) => (
  <svg viewBox="0 0 128 128" className={className} aria-hidden="true">
    <rect width="128" height="128" rx="30" fill="var(--accent)" />
    <rect x="19" y="30" width="90" height="68" rx="11" fill="#fff" />
    <circle cx="46" cy="56" r="10" fill="var(--accent)" />
    <path d="M29 82a17 16 0 0 1 34 0" fill="var(--accent)" />
    <path d="M74 55h20M74 68h14" stroke="var(--accent)" strokeWidth="6" strokeLinecap="round" />
  </svg>
)

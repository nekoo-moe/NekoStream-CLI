const LOGO = [
  "█▄  █ █▀▀▀ █  █ █▀▀█   ▄▀▀▀ ▀▀█▀▀ █▀▀█ █▀▀▀ █▀▀█ █▀▄▀█",
  "█ ▀▄█ █▀▀  █▄▀  █  █   ▀▀▀▄   █   █▀▀▄ █▀▀  █▄▄█ █ █ █",
  "▀   ▀ ▀▀▀▀ ▀  ▀ ▀▀▀▀   ▀▀▀▀   ▀   ▀  ▀ ▀▀▀▀ ▀  ▀ ▀   ▀",
];

export function CliWordmark() {
  return (
    <div className="cli-wordmark" role="img" aria-label="NekoStream">
      {LOGO.map((line, index) => (
        <span
          className={`cli-wordmark-line cli-wordmark-line-${index + 1}`}
          data-home-motion="logo-line"
          key={line}
        >
          {line}
        </span>
      ))}
    </div>
  );
}

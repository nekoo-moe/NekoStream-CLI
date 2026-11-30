import type { SVGProps } from "react";

export function BrandMark({ className = "" }: { className?: string }) {
  return (
    <svg
      className={className}
      width="32"
      height="32"
      viewBox="0 0 64 64"
      shapeRendering="crispEdges"
      aria-hidden="true"
    >
      {/* Keep the player logo's pixel geometry and grayscale palette. */}
      <rect width="64" height="64" fill="#202124" />
      <rect x="12" y="10" width="8" height="40" fill="#8c8d90" />
      <rect x="12" y="10" width="8" height="16" fill="#f4f4f5" />
      <rect x="20" y="18" width="8" height="8" fill="#f4f4f5" />
      <rect x="20" y="26" width="8" height="8" fill="#b9babc" />
      <rect x="28" y="26" width="8" height="8" fill="#ededee" />
      <rect x="28" y="34" width="8" height="8" fill="#8c8d90" />
      <rect x="36" y="34" width="8" height="8" fill="#ededee" />
      <rect x="44" y="10" width="8" height="40" fill="#8c8d90" />
      <rect x="44" y="10" width="8" height="24" fill="#f4f4f5" />
    </svg>
  );
}

export function GitHubMark({
  size = 18,
  ...props
}: SVGProps<SVGSVGElement> & { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="currentColor"
      aria-hidden="true"
      {...props}
    >
      <path d="M12 .75a11.25 11.25 0 0 0-3.558 21.924c.563.105.768-.244.768-.542 0-.267-.01-.975-.015-1.913-3.13.68-3.79-1.508-3.79-1.508-.512-1.3-1.25-1.646-1.25-1.646-1.022-.7.078-.685.078-.685 1.13.08 1.724 1.16 1.724 1.16 1.005 1.723 2.637 1.225 3.279.937.102-.728.393-1.225.714-1.507-2.499-.284-5.126-1.25-5.126-5.564 0-1.23.44-2.234 1.16-3.022-.116-.285-.503-1.43.11-2.98 0 0 .945-.303 3.094 1.154A10.78 10.78 0 0 1 12 6.19c.956.004 1.918.13 2.817.38 2.148-1.457 3.09-1.154 3.09-1.154.615 1.55.228 2.695.113 2.98.722.788 1.158 1.792 1.158 3.022 0 4.326-2.631 5.277-5.138 5.556.404.35.765 1.039.765 2.095 0 1.512-.014 2.732-.014 3.103 0 .3.202.652.774.541A11.25 11.25 0 0 0 12 .75Z" />
    </svg>
  );
}

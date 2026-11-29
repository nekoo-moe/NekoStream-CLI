import Link from "next/link";

export default function NotFound() {
  return (
    <main id="main-content" className="not-found">
      <span className="eyebrow">404</span>
      <h1>This page wandered off.</h1>
      <p>Trang này không tồn tại. Choose a guide to find your way back.</p>
      <div>
        <Link className="button button-primary" href="/en/docs">
          English guide
        </Link>
        <Link className="button button-secondary" href="/vi/docs">
          Hướng dẫn tiếng Việt
        </Link>
      </div>
    </main>
  );
}

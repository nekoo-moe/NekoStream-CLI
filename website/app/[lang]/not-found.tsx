import Link from "next/link";

export default function NotFound() {
  return (
    <main id="main-content" className="not-found">
      <h1>404</h1>
      <p>Page not found. Trang này không tồn tại.</p>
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

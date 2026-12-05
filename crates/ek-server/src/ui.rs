use axum::response::Html;

pub fn render_app_shell(title: &str, body: &str) -> Html<String> {
    Html(format!(
        r#"<!DOCTYPE html>
<html lang="en" data-theme="cobalt">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>{title} — Exam-Kraft Rust</title>
  <style>
    :root[data-theme='cobalt'] {{ --bg-canvas: #F1F5F9; --bg-surface: #FFFFFF; --bg-subtle: #F8FAFC; --bg-command: #0F172A; --border-crisp: #CBD5E1; --text-primary: #0F172A; --text-muted: #475569; --accent-primary: #2563EB; --accent-soft: #EFF6FF; }}
    :root[data-theme='teal'] {{ --accent-primary: #0D9488; --accent-soft: #F0FDFA; }}
    :root[data-theme='indigo'] {{ --accent-primary: #4F46E5; --accent-soft: #EEF2FF; }}
    html.hc {{ --bg-canvas: #FFFFFF; --bg-command: #000000; --border-crisp: #0F172A; --text-primary: #000000; --accent-primary: #0038A8; }}
    * {{ box-sizing: border-box; }}
    body {{ margin: 0; font-family: system-ui, -apple-system, sans-serif; background: var(--bg-canvas); color: var(--text-primary); height: 100vh; display: flex; flex-direction: column; }}
    .topbar {{ height: 44px; background: var(--bg-command); color: #fff; display: flex; align-items: center; justify-content: space-between; padding: 0 14px; font-size: 13px; }}
    .workbench {{ flex: 1; display: flex; min-height: 0; }}
    .explorer {{ width: 220px; background: var(--bg-subtle); border-right: 1px solid var(--border-crisp); padding: 12px; display: flex; flex-direction: column; gap: 6px; }}
    .explorer a {{ text-decoration: none; color: var(--text-primary); padding: 6px 10px; border-radius: 6px; font-size: 13px; font-weight: 500; }}
    .explorer a:hover {{ background: var(--accent-soft); color: var(--accent-primary); }}
    .main {{ flex: 1; padding: 20px; overflow-y: auto; }}
    .card {{ background: var(--bg-surface); border: 1px solid var(--border-crisp); border-radius: 10px; padding: 16px; margin-bottom: 14px; }}
    .btn {{ background: var(--accent-primary); color: #fff; border: none; border-radius: 6px; padding: 8px 14px; font-size: 13px; font-weight: 600; cursor: pointer; }}
    .statusbar {{ height: 26px; background: var(--bg-command); color: #cbd5e1; display: flex; align-items: center; justify-content: space-between; padding: 0 12px; font-size: 11px; font-family: monospace; }}
  </style>
</head>
<body>
  <header class="topbar">
    <div><strong>Exam-Kraft</strong> <span style="opacity:.75">Rust Web App</span></div>
    <div style="display:flex;gap:8px;">
      <button class="btn" style="padding:3px 8px;font-size:11px;" onclick="document.documentElement.dataset.theme='cobalt'">Cobalt</button>
      <button class="btn" style="padding:3px 8px;font-size:11px;background:#0D9488" onclick="document.documentElement.dataset.theme='teal'">Teal</button>
      <button class="btn" style="padding:3px 8px;font-size:11px;background:#4F46E5" onclick="document.documentElement.dataset.theme='indigo'">Indigo</button>
      <button class="btn" style="padding:3px 8px;font-size:11px;background:#334155" onclick="document.documentElement.classList.toggle('hc')">HC</button>
    </div>
  </header>
  {body}
  <footer class="statusbar">
    <span>● Connected (Rust / Axum)</span>
    <span>Exam-Kraft Pure Rust Web</span>
  </footer>
</body>
</html>"#
    ))
}

pub async fn login_page() -> Html<String> {
    render_app_shell(
        "Sign In",
        r#"<main class="main" style="display:flex;align-items:center;justify-content:center;">
  <div class="card" style="max-width:400px;width:100%;">
    <h2 style="margin-top:0;">Exam-Kraft Sign In</h2>
    <form id="login-form" style="display:flex;flex-direction:column;gap:10px;">
      <input id="login-username" name="username" placeholder="Username" required style="padding:8px;border:1px solid var(--border-crisp);border-radius:6px;" />
      <input id="login-password" name="password" type="password" placeholder="Password" required style="padding:8px;border:1px solid var(--border-crisp);border-radius:6px;" />
      <button type="submit" class="btn">Sign In</button>
    </form>
    <p id="login-msg" style="font-size:12px;color:#dc2626;"></p>
  </div>
</main>
<script>
document.getElementById('login-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  const res = await fetch('/api/v1/auth/login/', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      username: document.getElementById('login-username').value.trim(),
      password: document.getElementById('login-password').value.trim(),
    }),
  });
  const data = await res.json();
  if (res.ok) {
    localStorage.setItem('access_token', data.access);
    location.href = data.user.role === 'STUDENT' ? '/student' : data.user.role === 'FACULTY' ? '/teacher' : '/admin-portal';
  } else {
    document.getElementById('login-msg').textContent = data.message || 'Login failed';
  }
});
</script>"#,
    )
}

pub async fn portal_page(role_title: &str) -> Html<String> {
    render_app_shell(
        role_title,
        &format!(
            r#"<div class="workbench">
  <aside class="explorer">
    <div style="font-size:11px;font-weight:700;color:var(--text-muted);text-transform:uppercase;">Explorer</div>
    <a href="/admin-portal">Admin Portal</a>
    <a href="/teacher">Teacher Studio</a>
    <a href="/student">Student Portal</a>
    <a href="/login">Sign Out</a>
  </aside>
  <main class="main">
    <div class="card">
      <h1 style="margin-top:0;">{role_title}</h1>
      <p style="color:var(--text-muted);font-size:13px;">Served directly by the pure Rust <code>ek-server</code> web application.</p>
    </div>
  </main>
</div>"#
        ),
    )
}

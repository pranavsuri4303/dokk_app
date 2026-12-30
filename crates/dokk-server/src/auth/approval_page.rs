//! Self-contained HTML for the PKCE approval flow (`GET /auth/sessions/{id}`).
//!
//! The page must render without a server session so the browser can sign in
//! on the same origin first. It carries no external assets: all styling is
//! inline and every client-supplied string is HTML-escaped before
//! interpolation.

use uuid::Uuid;

use crate::store::UserRecord;

const CSS: &str = r#":root{color-scheme:dark}
*{box-sizing:border-box}
html,body{margin:0;min-height:100%}
body{background:#0b1214;color:#e7f4f4;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Helvetica,Arial,sans-serif;display:flex;align-items:center;justify-content:center;min-height:100vh;padding:24px}
.card{width:100%;max-width:420px;background:#122024;border:1px solid #2a3a3d;border-radius:12px;padding:32px}
.brand{display:flex;align-items:center;gap:10px;margin-bottom:24px;font-weight:600;font-size:17px}
.mark{width:28px;height:28px;border-radius:7px;background:#2dd4bf;color:#0b1214;display:inline-flex;align-items:center;justify-content:center;font-weight:700}
h1{font-size:21px;margin:0 0 8px;font-weight:600;line-height:1.3}
.muted{color:#99b0b6}
.app{margin:0 0 22px;line-height:1.5;color:#99b0b6}
.app strong{color:#e7f4f4;font-weight:600}
label{display:block;font-size:13px;color:#99b0b6;margin:0 0 6px}
input{width:100%;padding:10px 12px;background:#0b1214;border:1px solid #2a3a3d;border-radius:8px;color:#e7f4f4;font-size:15px;margin-bottom:16px}
input:focus{outline:none;border-color:#2dd4bf}
button{display:inline-flex;align-items:center;justify-content:center;font-size:15px;font-weight:600;border-radius:8px;padding:10px 18px;border:1px solid transparent;cursor:pointer}
button.primary{background:#2dd4bf;color:#0b1214;border-color:#2dd4bf}
button.primary:hover{background:#5eead4;border-color:#5eead4}
button.secondary{background:transparent;color:#e7f4f4;border-color:#2a3a3d}
button.secondary:hover{border-color:#99b0b6}
.error{color:#fca5a5;font-size:13px;margin:0 0 16px}
.user{display:flex;align-items:center;gap:12px;background:#0b1214;border:1px solid #2a3a3d;border-radius:8px;padding:12px 14px;margin:0 0 24px}
.avatar{width:36px;height:36px;border-radius:50%;background:#2a3a3d;color:#2dd4bf;display:inline-flex;align-items:center;justify-content:center;font-weight:700;font-size:14px;flex:none}
.user .name{font-weight:600;font-size:15px}
.user .email{color:#99b0b6;font-size:13px}
.actions{display:flex;gap:12px;justify-content:flex-end}
.actions form{margin:0}
.actions button{min-width:104px}
.full{width:100%;margin-top:6px}
.link{display:inline-block;margin-top:20px;color:#2dd4bf;text-decoration:none;font-size:14px}
.link:hover{text-decoration:underline}"#;

const SIGNIN_SCRIPT: &str = r"const form=document.getElementById('signin-form');
const error=document.getElementById('signin-error');
form.addEventListener('submit',async(e)=>{e.preventDefault();error.hidden=true;
const res=await fetch('/api/v1/auths/signin',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({email:form.email.value,password:form.password.value})});
if(res.ok){window.location.reload();return;}
let msg='Sign in failed. Check your email and password.';
try{const data=await res.json();if(data&&data.error)msg=data.error;}catch(_){}
error.textContent=msg;error.hidden=false;});";

/// Escape a string for safe interpolation into HTML text/attribute contexts.
pub(crate) fn escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn shell(title: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>{CSS}</style>\n</head>\n<body>\n{body}\n</body>\n</html>"
    )
}

fn brand() -> &'static str {
    "<div class=\"brand\"><span class=\"mark\" aria-hidden=\"true\">D</span><span>Dokk</span></div>"
}

/// Sign-in page shown to a browser with no valid `dokk_session` cookie.
pub(crate) fn signin_page(app_name: &str) -> String {
    let name = escape(app_name);
    let body = format!(
        r#"{brand}
<main class="card">
<h1>Sign in to Dokk</h1>
<p class="app"><strong>{name}</strong> is requesting access to your account.</p>
<form id="signin-form" novalidate>
<label for="email">Email</label>
<input id="email" name="email" type="email" autocomplete="username" required>
<label for="password">Password</label>
<input id="password" name="password" type="password" autocomplete="current-password" required>
<p id="signin-error" class="error" role="alert" hidden></p>
<button type="submit" class="primary full">Sign in</button>
</form>
</main>
<script>{SIGNIN_SCRIPT}</script>"#,
        brand = brand(),
    );
    shell("Sign in to Dokk", &body)
}

/// Approval page shown to an authenticated browser.
pub(crate) fn approve_page(app_name: &str, session_id: Uuid, user: &UserRecord) -> String {
    let name = escape(app_name);
    let user_name = escape(&user.name);
    let user_email = escape(&user.email);
    let avatar = escape(&initials(&user.name));
    let body = format!(
        r#"{brand}
<main class="card">
<h1>Authorize application</h1>
<p class="app"><strong>{name}</strong> wants to access your Dokk account.</p>
<div class="user">
<span class="avatar" aria-hidden="true">{avatar}</span>
<div>
<div class="name">{user_name}</div>
<div class="email">{user_email}</div>
</div>
</div>
<div class="actions">
<form method="post" action="/api/v1/auths/sessions/{session_id}/authorize">
<input type="hidden" name="action" value="deny">
<button type="submit" class="secondary">Deny</button>
</form>
<form method="post" action="/api/v1/auths/sessions/{session_id}/authorize">
<input type="hidden" name="action" value="approve">
<button type="submit" class="primary">Approve</button>
</form>
</div>
</main>"#,
        brand = brand(),
    );
    shell("Authorize Dokk", &body)
}

/// Friendly error page for an unknown or expired session request.
pub(crate) fn error_page(title: &str, message: &str) -> String {
    let body = format!(
        r#"{brand}
<main class="card">
<h1>{title}</h1>
<p class="app">{message}</p>
<a class="link" href="/">Back to Dokk</a>
</main>"#,
        brand = brand(),
    );
    shell(title, &body)
}

fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(c) = word.chars().next() {
            out.push(c.to_ascii_uppercase());
        }
    }
    if out.is_empty() {
        "DK".to_string()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_neutralizes_markup() {
        assert_eq!(escape("<script>&\"'"), "&lt;script&gt;&amp;&quot;&#39;");
        assert_eq!(escape("plain"), "plain");
    }

    #[test]
    fn signin_page_escapes_app_name() {
        let html = signin_page("<script>alert(1)</script>");
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("id=\"signin-form\""));
        assert!(html.contains("/api/v1/auths/signin"));
    }

    #[test]
    fn approve_page_escapes_user_content() {
        let user = UserRecord {
            id: Uuid::nil(),
            email: "a\"@b.com".into(),
            name: "<img src=x>".into(),
            role: "user".into(),
            profile_image_url: None,
        };
        let html = approve_page("<script>x</script>", Uuid::nil(), &user);
        assert!(!html.contains("<img src=x>"));
        assert!(!html.contains("<script>x</script>"));
        assert!(html.contains("value=\"approve\""));
        assert!(html.contains("value=\"deny\""));
    }

    #[test]
    fn initials_take_up_to_two_words() {
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("single"), "S");
        assert_eq!(initials("   "), "DK");
    }
}

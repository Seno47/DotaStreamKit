//! Flags bundled for offline rendering.
pub(super) fn svg(country: &str) -> Option<&'static str> {
    match country {
        "by" => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20"><path fill="#c8313e" d="M0 0h30v13.2H0z"/><path fill="#4aa657" d="M0 13.2h30V20H0z"/><path fill="#fff" d="M0 0h6v20H0z"/><path fill="#c8313e" d="M1 1h1v2H1zm2 2h1v2H3zM1 5h1v2H1zm2 2h1v2H3zM1 9h1v2H1zm2 2h1v2H3zm-2 4h1v2H1zm2 2h1v2H3z"/></svg>"##,
        ),
        "ru" => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20"><path fill="#fff" d="M0 0h30v20H0z"/><path fill="#1f4ba8" d="M0 6.67h30v6.66H0z"/><path fill="#d52b1e" d="M0 13.33h30V20H0z"/></svg>"##,
        ),
        "ua" => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20"><path fill="#005bbb" d="M0 0h30v10H0z"/><path fill="#ffd500" d="M0 10h30v10H0z"/></svg>"##,
        ),
        "se" => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20"><path fill="#006aa7" d="M0 0h30v20H0z"/><path fill="#fecc00" d="M0 8h30v4H0z"/><path fill="#fecc00" d="M9 0h4v20H9z"/></svg>"##,
        ),
        "us" => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20"><path fill="#b22234" d="M0 0h30v20H0z"/><path stroke="#fff" stroke-width="1.54" d="M0 2.31h30M0 5.38h30M0 8.46h30M0 11.54h30M0 14.62h30M0 17.69h30"/><path fill="#3c3b6e" d="M0 0h12.4v10.8H0z"/></svg>"##,
        ),
        "kz" => Some(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20"><path fill="#00afca" d="M0 0h30v20H0z"/><circle cx="15" cy="9" r="3.2" fill="#f6c400"/><path fill="#f6c400" d="M14 12h2l-1 3zM4 0h1.6v20H4z"/></svg>"##,
        ),
        _ => None,
    }
}

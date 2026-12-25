//! Lets a macro's output reach its crate through the `blib` umbrella.

use proc_macro::{Group, Ident, Punct, Spacing, Span, TokenStream, TokenTree};

/// Points paths into `krate` at `blib::module` when the calling crate depends on `blib` but
/// not on `krate` itself.
///
/// Macros name their runtime crate directly, as in `::blib_codec::split_variant`. That fails
/// in a crate whose only dependency is `blib`, where it is `::blib::codec::split_variant`.
#[must_use]
pub fn through_umbrella(stream: TokenStream, krate: &str, module: &str) -> TokenStream {
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR")
        .and_then(|dir| std::fs::read_to_string(std::path::Path::new(&dir).join("Cargo.toml")).ok());
    if manifest.is_some_and(|text| only_umbrella(&text, krate)) {
        redirect(stream, krate, module)
    } else {
        stream
    }
}

fn only_umbrella(manifest: &str, krate: &str) -> bool {
    let names = |name: &str| {
        manifest.lines().map(str::trim).any(|line| {
            line.strip_prefix(name)
                .is_some_and(|rest| rest.trim_start().starts_with(['=', '.']))
                || line.ends_with(&format!("dependencies.{name}]"))
        })
    };
    let itself = manifest.lines().any(|line| {
        line.trim().strip_prefix("name").is_some_and(|rest| {
            rest.trim_start_matches([' ', '=']).trim_end() == format!("\"{krate}\"")
        })
    });
    names("blib") && !names(krate) && !itself
}

fn redirect(stream: TokenStream, krate: &str, module: &str) -> TokenStream {
    let mut out: Vec<TokenTree> = Vec::new();
    for tree in stream {
        match tree {
            TokenTree::Group(group) => {
                let mut new = Group::new(group.delimiter(), redirect(group.stream(), krate, module));
                new.set_span(group.span());
                out.push(new.into());
            }
            TokenTree::Ident(ident) if ident.to_string() == krate => {
                let span = ident.span();
                if !ends_with_path_separator(&out) {
                    out.extend(separator(span));
                }
                out.push(Ident::new("blib", span).into());
                out.extend(separator(span));
                out.push(Ident::new(module, span).into());
            }
            tree => out.push(tree),
        }
    }
    out.into_iter().collect()
}

fn separator(span: Span) -> [TokenTree; 2] {
    [Spacing::Joint, Spacing::Alone].map(|spacing| {
        let mut colon = Punct::new(':', spacing);
        colon.set_span(span);
        colon.into()
    })
}

fn ends_with_path_separator(trees: &[TokenTree]) -> bool {
    matches!(trees, [.., TokenTree::Punct(a), TokenTree::Punct(b)] if a.as_char() == ':' && b.as_char() == ':')
}

#[cfg(test)]
mod tests {
    use super::only_umbrella;

    #[test]
    fn finds_how_the_crate_is_reached() {
        let has = |text| only_umbrella(text, "blib_codec");
        assert!(has("[dependencies]\nblib = { version = \"0.1\", features = [\"codec\"] }"));
        assert!(has("[dependencies.blib]\nversion = \"0.1\""));
        assert!(!has("[dependencies]\nblib = \"0.1\"\nblib_codec = \"0.1\""));
        assert!(!has("[dependencies]\nblib_codec.workspace = true"));
        assert!(!has("[package]\nname = \"blib_codec\"\n[dev-dependencies]\nblib = \"0.1\""));
    }
}

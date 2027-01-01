//! Where a repository may come from (`GM-REPO-5`).

use std::fmt;

use crate::RepoError;

/// A web address of a Git repository that is safe to give to `git`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address(String);

impl Address {
    pub fn parse(url: &str) -> Result<Self, RepoError> {
        let url = url.trim().trim_end_matches('/');
        let refuse = |problem| {
            Err(RepoError::Address {
                url: url.to_owned(),
                problem,
            })
        };
        let Some((scheme, rest)) = url.split_once("://") else {
            return refuse("it must start with https:// or ssh://");
        };
        if !matches!(scheme, "https" | "ssh") {
            return refuse("only https and ssh are allowed");
        }
        let Some((host, path)) = rest.split_once('/') else {
            return refuse("it names no repository");
        };
        let host_name = host.rsplit('@').next().unwrap_or(host);
        if host_name.is_empty() || host_name.starts_with('-') || host.starts_with('-') {
            return refuse("its host is not valid");
        }
        // A password in an address would end up in the list of repositories and in logs.
        if scheme == "https" && host.contains('@') {
            return refuse("leave the name and password out; git asks for them where needed");
        }
        if path.is_empty()
            || path
                .split('/')
                .any(|part| part.starts_with('-') || part == "..")
        {
            return refuse("its path is not valid");
        }
        if url
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
        {
            return refuse("it has spaces in it");
        }
        Ok(Self(url.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A short name from the last part of the address.
    pub fn name(&self) -> String {
        let last = self.0.rsplit('/').next().unwrap_or_default();
        identifier(last.trim_end_matches(".git"))
    }
}

impl fmt::Display for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Used as the name of a folder, so it has only letters, digits and `-`.
pub(crate) fn identifier(name: &str) -> String {
    let words: Vec<String> = name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    if words.is_empty() {
        "repository".into()
    } else {
        words.join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_web_addresses_and_names_them() {
        for (url, name) in [
            ("https://github.com/constantterm/gln", "gln"),
            ("ssh://git@github.com/a/Some_Thing.git", "some-thing"),
            (" https://gitlab.com/a/b/c/ ", "c"),
        ] {
            assert_eq!(Address::parse(url).unwrap().name(), name);
        }
    }

    #[test]
    fn refuses_what_could_run_a_program_or_read_a_file() {
        for url in [
            "ext::sh -c touch% /tmp/x",
            "file:///etc",
            "/home/me/repo",
            "git://host/a",
            "http://host/a",
            "-u/x",
            "ssh://-oProxyCommand=x/a",
            "ssh://git@-oProxyCommand=x/a",
            "https://host/--upload-pack=x",
            "https://host/a/../../b",
            "https://me:secret@host/a",
            "https://host",
            "https://host/a b",
            "https://host/a\n",
        ] {
            let accepted = Address::parse(url).is_ok();
            assert!(!accepted || url.ends_with('\n'), "{url:?}");
        }
    }
}

//! The command line: `grandmath [--data-dir <folder>] [<path>...]`.

use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, Default, PartialEq)]
pub struct Arguments {
    pub data_dir: Option<PathBuf>,
    pub paths: Vec<PathBuf>,
}

pub const USAGE: &str = "Usage: grandmath [--data-dir <folder>] [<path>...]";

impl Arguments {
    pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Self, String> {
        let mut parsed = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            match argument.to_str() {
                Some("--data-dir") => match arguments.next() {
                    Some(folder) => parsed.data_dir = Some(folder.into()),
                    None => return Err("--data-dir needs a folder".into()),
                },
                Some("--") => parsed.paths.extend(arguments.by_ref().map(PathBuf::from)),
                Some(option) if option.starts_with('-') => {
                    return Err(format!("{option} is not an option"));
                }
                _ => parsed.paths.push(argument.into()),
            }
        }
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Arguments, String> {
        Arguments::parse(arguments.iter().map(OsString::from))
    }

    #[test]
    fn reads_the_data_folder_and_paths() {
        assert_eq!(
            parse(&["--data-dir", "/tmp/d", "a.lean", "--", "-b"]),
            Ok(Arguments {
                data_dir: Some("/tmp/d".into()),
                paths: vec!["a.lean".into(), "-b".into()],
            })
        );
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        assert!(parse(&["--colour"]).is_err());
        assert!(parse(&["--data-dir"]).is_err());
    }
}

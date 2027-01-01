//! Names in one piece of text, so that a search reads memory from front to back.

use std::collections::{HashMap, HashSet};

use rayon::prelude::*;

use crate::IndexError;

const CHUNK: usize = 16_384;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Names {
    /// Names, each with a line break after it.
    text: String,
    /// Where each name starts, and the length of `text`.
    starts: Vec<u32>,
}

impl Names {
    /// Adds names that each have a line break after them.
    pub fn push_lines(&mut self, lines: &str) -> Result<(), IndexError> {
        let base = self.text.len();
        u32::try_from(base + lines.len()).map_err(|_| IndexError::TooLarge)?;
        let mut start = 0;
        for end in memchr::memchr_iter(b'\n', lines.as_bytes()) {
            self.starts
                .push(u32::try_from(base + start).unwrap_or(u32::MAX));
            start = end + 1;
        }
        self.text.push_str(lines);
        Ok(())
    }

    /// Some names as they were added.
    pub fn lines(&self, which: std::ops::Range<usize>) -> &str {
        &self.text[self.starts[which.start] as usize..self.starts[which.end] as usize]
    }

    /// Call it once, after the last name.
    pub fn finish(&mut self) {
        self.starts
            .push(u32::try_from(self.text.len()).unwrap_or(u32::MAX));
    }

    pub fn from_text(text: String) -> Result<Self, IndexError> {
        u32::try_from(text.len()).map_err(|_| IndexError::TooLarge)?;
        let mut names = Self {
            starts: std::iter::once(0)
                .chain(
                    memchr::memchr_iter(b'\n', text.as_bytes())
                        .map(|at| u32::try_from(at + 1).unwrap_or(u32::MAX)),
                )
                .collect(),
            ..Self::default()
        };
        names.text = text;
        Ok(names)
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len(&self) -> usize {
        self.starts.len().saturating_sub(1)
    }

    fn span(&self, at: usize) -> std::ops::Range<usize> {
        self.starts[at] as usize..self.starts[at + 1] as usize - 1
    }

    pub fn get(&self, at: usize) -> &str {
        &self.text[self.span(at)]
    }

    pub fn find(&self, name: &str) -> impl Iterator<Item = usize> {
        self.find_all(&HashSet::from([name]))
            .remove(name)
            .unwrap_or_default()
            .into_iter()
    }

    /// Every place where one of the wanted names stands, in one pass over all names.
    pub fn find_all<'name>(&self, wanted: &HashSet<&'name str>) -> HashMap<&'name str, Vec<usize>> {
        // Most names have a length that nobody asked for, and need no hash.
        let mut lengths = vec![false; wanted.iter().map(|name| name.len()).max().unwrap_or(0) + 1];
        for name in wanted {
            lengths[name.len()] = true;
        }
        let count = self.len();
        let hits: Vec<(&str, usize)> = (0..count.div_ceil(CHUNK))
            .into_par_iter()
            .flat_map_iter(|chunk| {
                let first = chunk * CHUNK;
                (first..(first + CHUNK).min(count)).filter_map(|at| {
                    let name = self.get(at);
                    let possible = lengths.get(name.len()).copied().unwrap_or(false);
                    let name = possible.then(|| wanted.get(name)).flatten()?;
                    Some((*name, at))
                })
            })
            .collect();
        let mut found: HashMap<&str, Vec<usize>> = HashMap::new();
        for (name, at) in hits {
            found.entry(name).or_default().push(at);
        }
        found
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<usize> {
        let query = query.to_ascii_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        let Some(longest) = words.iter().max_by_key(|word| word.len()) else {
            return Vec::new();
        };
        let finder = memchr::memmem::Finder::new(longest.as_bytes());
        let count = self.len();
        let mut found: Vec<(u8, usize, usize)> = (0..count.div_ceil(CHUNK))
            .into_par_iter()
            .flat_map_iter(|chunk| {
                let first = chunk * CHUNK;
                let last = (first + CHUNK).min(count);
                // Made small here and not kept: a library can have 400 MB of names. Only
                // ASCII letters change, so positions agree.
                let text = self.text[self.starts[first] as usize..self.starts[last] as usize]
                    .to_ascii_lowercase();
                let base = self.starts[first] as usize;
                let mut hits = Vec::new();
                let mut at = first;
                let mut from = 0;
                while let Some(position) = finder.find(&text.as_bytes()[from..]) {
                    let position = base + from + position;
                    at += self.starts[at + 1..=last]
                        .partition_point(|start| *start as usize <= position);
                    let name = &text
                        [self.starts[at] as usize - base..self.starts[at + 1] as usize - 1 - base];
                    if words.iter().all(|word| name.contains(word)) {
                        hits.push((rank(name, words[words.len() - 1]), name.len(), at));
                    }
                    at += 1;
                    if at >= last {
                        break;
                    }
                    from = self.starts[at] as usize - base;
                }
                hits
            })
            .collect();
        if found.len() > limit && limit > 0 {
            found.select_nth_unstable(limit - 1);
        }
        found.truncate(limit);
        found.sort_unstable();
        found.into_iter().map(|(_, _, at)| at).collect()
    }
}

/// Lower is better: the whole name, its last part, the start of its last part, the start of
/// any part, anywhere.
fn rank(name: &str, word: &str) -> u8 {
    let last = name.rsplit('.').next().unwrap_or(name);
    if name == word {
        0
    } else if last == word {
        1
    } else if name.ends_with(word) && word.contains('.') {
        2
    } else if last.starts_with(word) {
        3
    } else if name.split(['.', '_']).any(|part| part.starts_with(word)) {
        4
    } else {
        5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Names {
        let mut names = Names::default();
        for name in list {
            names.push_lines(&format!("{name}\n")).unwrap();
        }
        names.finish();
        names
    }

    #[test]
    fn the_closest_names_come_first() {
        let list = [
            "Int.gcd_comm",
            "Nat.gcd",
            "gcd",
            "Nat.lcm",
            "Nat.gcdA",
            "Nat.x_gcd",
        ];
        let names = names(&list);
        let found: Vec<&str> = names
            .search("GCD", 10)
            .into_iter()
            .map(|at| names.get(at))
            .collect();
        assert_eq!(
            found,
            ["gcd", "Nat.gcd", "Nat.gcdA", "Int.gcd_comm", "Nat.x_gcd"]
        );
        assert_eq!(names.search("nat gcd", 2).len(), 2);
        assert_eq!(names.search("  ", 2), Vec::<usize>::new());
        assert_eq!(names.search("gcd", 0), Vec::<usize>::new());
    }

    #[test]
    fn finds_exact_names_only() {
        let names = names(&["A.b", "b", "ba", "α.β"]);
        let find = |name| names.find(name).collect::<Vec<_>>();
        assert_eq!(find("b"), [1]);
        assert_eq!(find("α.β"), [3]);
        assert!(find("a").is_empty());
        assert!(find("").is_empty());
    }

    #[test]
    fn search_crosses_chunks() {
        let list: Vec<String> = (0..CHUNK * 2 + 5).map(|n| format!("n{n}")).collect();
        let names = names(&list.iter().map(String::as_str).collect::<Vec<_>>());
        let wanted = CHUNK * 2 + 4;
        assert_eq!(names.search(&format!("n{wanted}"), 5), [wanted]);
        assert_eq!(names.search("n1638", 100).len(), 1 + 10);
    }
}

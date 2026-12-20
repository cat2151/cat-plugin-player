//! ADR 0002: exclude the running clock from the favorite comparison.
use crate::config::PluginKey;

#[cfg(test)]
#[path = "zebralette3_tests.rs"]
pub(crate) mod tests;

const COMPRESSED: &str = "// Section for ugly compressed binary Data\n// DON'T TOUCH THIS\n\n$$$$";
/// Letters standing for the words listed before the data, in list order.
const WORD_LETTERS: &[u8; 36] = b"qrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// Verified states expand to 282468 bytes; refuse to expand much more.
const MAX_EXPANDED: usize = 1 << 20;
/// A chunk holding nothing but a u32 that grows while the plugin processes audio.
const CLOCK_CHUNK: usize = 512;
const CLOCK_HEADER: [u8; 16] = *b"cbMA\x04\0\0\0\0\0\0\0\0\0\0\0";
const CLOCK: usize = CLOCK_CHUNK + CLOCK_HEADER.len();

/// The compressed section also holds the drawn curves, which are the sound, so it is
/// compared expanded: the clock changes the word list, and with it unrelated letters.
pub(super) fn same_sound(plugin: &PluginKey, left: &[u8], right: &[u8]) -> bool {
    if plugin.format != "CLAP" || plugin.id != cmrt_core::ZEBRALETTE3_PLUGIN_ID {
        return false;
    }
    match (split(left), split(right)) {
        (Some((left, left_data)), Some((right, right_data))) => {
            left == right
                && without_clock(left_data).is_some_and(|left| {
                    without_clock(right_data).is_some_and(|right| left == right)
                })
        }
        _ => false,
    }
}

/// The settings text and the compressed data of a verified build's state.
fn split(state: &[u8]) -> Option<(&str, &str)> {
    let (settings, data) = std::str::from_utf8(state).ok()?.split_once(COMPRESSED)?;
    ["#AM=Zebralette3", "#Vers=1", "#Endian=little", "Rev=20399"]
        .iter()
        .all(|known| settings.lines().any(|line| line == *known))
        .then_some((settings, data))
}

fn without_clock(data: &str) -> Option<Vec<u8>> {
    let mut bytes = expand(data)?;
    if bytes.get(CLOCK_CHUNK..CLOCK)? != CLOCK_HEADER {
        return None;
    }
    bytes.get_mut(CLOCK..CLOCK + 4)?.fill(0);
    Some(bytes)
}

/// `<length>\n?<word>:<word>...!<units>=<checksum>`: a unit is a word's letter or a byte
/// as two letters `a`-`p`, followed by how many more times it repeats.
fn expand(data: &str) -> Option<Vec<u8>> {
    let (length, rest) = data.split_once("\n?")?;
    let length = length.parse().ok().filter(|n| *n <= MAX_EXPANDED)?;
    let packed: Vec<u8> = rest
        .strip_suffix("\n\0\0")?
        .bytes()
        .filter(|b| *b != b'\n')
        .collect();
    let end = packed.iter().rposition(|b| *b == b'=')?;
    let start = packed.iter().position(|b| *b == b'!')?;
    let words: Vec<Vec<u8>> = packed
        .get(..start)?
        .split(|b| *b == b':')
        .map(|word| word.chunks(2).map(byte).collect())
        .collect::<Option<_>>()?;
    let mut units = packed.get(start + 1..end)?;
    let mut bytes = Vec::with_capacity(length);
    while let Some(first) = units.first() {
        let literal;
        let (unit, used): (&[u8], usize) = match WORD_LETTERS.iter().position(|l| l == first) {
            Some(word) => (words.get(word)?, 1),
            None => {
                literal = [byte(units.get(..2)?)?];
                (&literal, 2)
            }
        };
        units = &units[used..];
        let digits = units.iter().take_while(|b| b.is_ascii_digit()).count();
        let repeats = match digits {
            0 => 0,
            _ => std::str::from_utf8(&units[..digits])
                .ok()?
                .parse::<usize>()
                .ok()?,
        };
        units = &units[digits..];
        let added = repeats.checked_add(1)?.checked_mul(unit.len())?;
        if added > length - bytes.len() {
            return None;
        }
        bytes.extend(unit.iter().cycle().take(added));
    }
    (bytes.len() == length).then_some(bytes)
}

/// Two letters `a`-`p`, high half first.
fn byte(letters: &[u8]) -> Option<u8> {
    match letters {
        [high @ b'a'..=b'p', low @ b'a'..=b'p'] => Some((high - b'a') << 4 | (low - b'a')),
        _ => None,
    }
}

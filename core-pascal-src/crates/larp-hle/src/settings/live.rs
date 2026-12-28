//! `LARP_SETTINGS_LIVE=<file>`: options changed while the title runs, for
//! comparing settings in one run instead of one start for each.
//!
//! The file holds `key = value` lines with the keys and values of
//! `settings.ini`. It is read again whenever it changes. An option in it is
//! given the way the menu gives one, but nothing is written to
//! `settings.ini`; it also wins over the option's environment variable. An
//! option no longer in it goes back to what the run had before. One that
//! only takes effect at the next start is refused. The file is first read
//! once the game has been in play for [`PLAY_TICKS`] frames.
//!
//! `<file>.frames.csv` gets the frames begun so far every quarter second
//! (`unix_ms,frames`), so the time a frame takes under each choice can be
//! worked out for any stretch of the run.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use larp_game::settings::When;

use super::{Opt, Pick, QUEUED, State, file, ours, parse, state};

/// Frames in play before the file is first read. A render scale given any
/// earlier has the title run its frame reset while it is starting or on its
/// loading screen, and it reads a null pointer there (title+0xBFB84C at the
/// first frame, title+0x577D579 at the 60th).
const PLAY_TICKS: u64 = 30;

/// The frames in play so far ([`played`]).
static PLAYED: AtomicU64 = AtomicU64::new(0);

/// The title's in-game tick has returned (`larp_game::hooks::Hooks::ingame_tick`):
/// the loading screen's frames do not come through it.
pub fn played() {
    PLAYED.fetch_add(1, Ordering::Relaxed);
}

/// What an option was before the file took it.
struct Held {
    running: Pick,
    env: Option<(String, f64)>,
}

type HeldOptions = HashMap<&'static str, Held>;

/// Starts the thread that follows the file, if the variable names one.
pub(super) fn start() {
    let Some(path) = std::env::var_os("LARP_SETTINGS_LIVE").filter(|p| !p.is_empty()) else { return };
    let path = PathBuf::from(path);
    let made = std::thread::Builder::new().name("larp-settings-live".into()).spawn(move || follow(&path));
    if let Err(e) = made {
        tracing::warn!(error = %e, "no thread to read LARP_SETTINGS_LIVE");
    }
}

fn follow(path: &std::path::Path) {
    let mut frames = {
        let mut name = path.as_os_str().to_owned();
        name.push(".frames.csv");
        std::fs::File::create(name)
            .inspect_err(|e| tracing::warn!(error = %e, "settings live: no frame counts will be written"))
            .ok()
    };
    let (mut seen, mut held) = (None, HeldOptions::new());
    loop {
        // The content, not its time: two quick writes can share a time.
        if PLAYED.load(Ordering::Relaxed) >= PLAY_TICKS
            && let Ok(text) = std::fs::read_to_string(path)
            && seen.as_ref() != Some(&text)
        {
            // Not before the title's own values are known: what is asked then waits.
            let said = state().as_mut().filter(|s| s.applied).map(|s| take(s, &mut held, &text));
            if let Some((given, refused)) = said {
                tracing::info!(given = given.join(", "), "settings live: file read");
                for why in refused {
                    tracing::warn!("settings live: {why}");
                }
                seen = Some(text);
            }
        }
        if let Some(f) = &mut frames {
            let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
            if writeln!(f, "{ms},{}", larp_gpu::frame::current()).is_err() {
                frames = None;
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Gives what `text` asks for and takes back what it no longer names. What
/// was given, and why the rest was not.
fn take(s: &mut State, held: &mut HeldOptions, text: &str) -> (Vec<String>, Vec<String>) {
    let (mut given, mut refused) = (Vec::new(), Vec::new());
    let mut asked: HashMap<&'static str, Pick> = HashMap::new();
    let wanted = file::File::parse(text);
    for e in wanted.entries() {
        let Some(o) = s.opts.iter().find(|o| o.def.key == e.key) else {
            refused.push(format!("unknown key `{}`", e.key));
            continue;
        };
        if let When::Start(why) = o.when(s.live) {
            refused.push(format!("{} takes effect at the next start only ({why})", e.key));
            continue;
        }
        match parse(o.def, e.value) {
            Some(pick) => {
                asked.insert(o.def.key, pick);
            }
            None => refused.push(format!("`{}` is not a value of {}", e.value, e.key)),
        }
    }
    for o in &mut s.opts {
        let key = o.def.key;
        let pick = match (asked.get(key), held.contains_key(key)) {
            (Some(&pick), true) => {
                if o.queued.unwrap_or(o.running) == pick {
                    continue;
                }
                pick
            }
            (Some(&pick), false) => {
                held.insert(key, Held { running: o.running, env: o.env.take() });
                pick
            }
            (None, true) => {
                let before = held.remove(key).expect("held, just asked");
                o.env = before.env;
                before.running
            }
            (None, false) => continue,
        };
        give(o, pick);
        given.push(format!("{key}={}", o.text(pick)));
    }
    (given, refused)
}

fn give(o: &mut Opt, pick: Pick) {
    if o.def.target.in_block() {
        o.queued = Some(pick);
        QUEUED.store(true, Ordering::Release);
    } else {
        o.running = pick;
        ours(o.def.target, o.written());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Layer options only reach shared state through `ours`, and block
    /// options only through `QUEUED`; both are put back at the end.
    #[test]
    fn the_file_wins_over_the_environment_and_gives_everything_back() {
        let ini = file::File::parse("[picture]\ncrowd_density = 50%\nparticle_quality = high\n");
        let mut opts = super::super::options(Path::new("settings.ini"), &ini);
        for o in &mut opts {
            o.env = None;
        }
        let mut s = State {
            path: PathBuf::from("settings.ini"),
            file: ini,
            opts,
            menu: Default::default(),
            manager: None,
            live: true,
            applied: true,
        };
        let at = |s: &State, key: &str| s.opts.iter().position(|o| o.def.key == key).unwrap();
        let (crowd, particles, rate) = (at(&s, "crowd_density"), at(&s, "particle_quality"), at(&s, "frame_rate"));
        s.opts[rate].env = Some(("60".into(), 60.0));
        let mut held = HeldOptions::new();

        let text = "crowd_density = 0%\nparticle_quality = low\nframe_rate = 30\nresolution = 1280x720\nnope = 1\nfur_display_quality = best\n";
        let (given, refused) = take(&mut s, &mut held, text);
        assert_eq!((given.len(), refused.len()), (3, 3), "{given:?} {refused:?}");
        assert_eq!(s.opts[crowd].written(), Some(0.0));
        assert_eq!(s.opts[particles].queued, Some(Some(0)));
        assert_eq!(s.opts[rate].queued, Some(parse(s.opts[rate].def, "30").unwrap()));
        assert_eq!(s.opts[rate].env, None);
        // The saved choice is the player's, not the file's.
        assert_eq!(s.opts[particles].wanted, Some(2));

        // The title takes what was queued; the same file asks nothing more.
        for o in &mut s.opts {
            if let Some(pick) = o.queued.take() {
                o.running = pick;
            }
        }
        assert!(take(&mut s, &mut held, text).0.is_empty());

        assert_eq!(take(&mut s, &mut held, "").0.len(), 3);
        assert!(held.is_empty());
        assert_eq!(s.opts[crowd].written(), Some(0.5));
        assert_eq!(s.opts[particles].queued, Some(Some(2)));
        assert_eq!(s.opts[rate].written(), Some(60.0));
        QUEUED.store(false, Ordering::Release);
        ours(s.opts[crowd].def.target, None);
    }
}

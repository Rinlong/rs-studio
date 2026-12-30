//! Bounded, allow-listed observations for the current Play invocation.
//! Never copy raw localization samples, VISE configuration or absolute paths.
use std::{fs, io::Read, path::{Path, PathBuf}, sync::Mutex, time::{SystemTime,UNIX_EPOCH}};

static PLAY: Mutex<Option<Session>> = Mutex::new(None);

struct Session {
    id: String,
    root: PathBuf,
    start: SystemTime,
    prior: Vec<(PathBuf,Option<SystemTime>)>,
}
fn modified(p:&Path)->Option<SystemTime>{fs::metadata(p).ok()?.modified().ok()}

pub fn begin(root:&Path) -> String {
    let mut paths=vec![root.join("mods/rinphetamin-VietHoa.log"),root.join("native/mods/rinphetamin-VietHoa.log"),
        root.join("native/vise.log"),root.join("vise.log")];
    if let Some(dir)=std::env::var_os("LARP_MODS_DIR").filter(|v|!v.is_empty()){
        let extra=root.join(dir).join("rinphetamin-VietHoa.log");
        if !paths.contains(&extra){paths.insert(0,extra);}
    }
    let prior=paths.into_iter().map(|p|{let time=modified(&p);(p,time)}).collect();
    let start=SystemTime::now();
    let id=format!("{:x}",start.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos());
    *PLAY.lock().unwrap()=Some(Session {id:id.clone(),root:root.into(),start,prior});
    id
}

fn current(path:&Path,prior:Option<SystemTime>,start:SystemTime)->Option<String>{
    let m=modified(path)?;
    if m < start || Some(m)==prior {return None;}
    let mut buf=vec![];
    fs::File::open(path).ok()?.take(256*1024).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).to_string())
}
fn log_session_token(log: &str) -> Option<&str> {
    for line in log.lines().take(5) {
        if let Some(rest) = line.split("session=").nth(1) {
            let token = rest
                .split(|c: char| c.is_whitespace() || c == ')' || c == ',' || c == ';')
                .next()
                .unwrap_or_default();
            if !token.is_empty() {
                return Some(token);
            }
        }
    }
    None
}

/// If the DLL logged `session=<id>`, it must match the current Play session ID.
/// Older shipped DLLs (v2.2 / v2.1) without `session=` fall back to the strict mtime gate.
fn matches_session(log: &str, session_id: &str) -> bool {
    match log_session_token(log) {
        Some(found) => found == session_id,
        None => true,
    }
}

fn classify(s:&str)->&'static str{
    if s.contains("ERROR installing") {"error"}
    else if s.contains("disabled via") {"disabled"}
    else if s.contains("no .dtx") {"missing"}
    else if s.contains("text hook installed") && s.contains(".gfx font(s) active") &&
        s.contains("text hit #") && s.contains("gfx replaced:") {"confirmed"}
    else if s.contains("text hook installed") || s.contains(".gfx font(s) active") {"partial"}
    else {"unknown"}
}
pub fn summary(root:&Path)->(String,&'static str,String) {
    let lock=PLAY.lock().unwrap();
    let Some(play)=lock.as_ref().filter(|s|s.root==root) else {
        return ("unknown".into(),"unknown","session=unknown\n".into());
    };
    let mut vh="unknown";
    let mut report=format!("session={}\n",play.id);
    let mut seen=0;
    let mut stale_ignored=false;
    for (p,before) in &play.prior {
        if let Some(s)=current(p,*before,play.start){
            if p.ends_with("vise.log"){
                let loaded=s.lines().filter(|x|x.contains("loaded plugin '")).count();
                let errors=s.lines().filter(|x|x.contains("[ERROR]")).count();
                let partial=s.contains("some features are off");
                report.push_str(&format!("vise plugins={loaded} errors={errors} partial={partial}\n"));
            } else {
                if !matches_session(&s, &play.id) {
                    stale_ignored = true;
                    continue;
                }
                seen+=1;
                vh=if seen==1 {classify(&s)} else {"ambiguous"};
                report.push_str(&format!("viethoa text={} font={} text_hit={} gfx_replaced={}\n",
                    s.contains("text hook installed"),s.contains(".gfx font(s) active"),s.contains("text hit #"),s.contains("gfx replaced:")));
            }
        }
    }
    if stale_ignored {
        report.push_str("stale_ignored=true\n");
    }
    report.push_str(&format!("viethoa_state={vh}\n"));
    (play.id.clone(),vh,report)
}
pub fn localization(root:&Path)->&'static str{summary(root).1}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn confirmation_needs_both_outputs_and_fresh_file(){
        let s="text hook installed 1 .gfx font(s) active";
        assert_eq!(classify(s),"partial");
        let full=format!("{s} text hit #1 gfx replaced:");
        assert_eq!(classify(&full),"confirmed");
        assert_eq!(classify(&format!("{full} ERROR installing")),"error");
        let f=tempfile::NamedTempFile::new().unwrap();
        fs::write(f.path(),full).unwrap();
        assert!(current(f.path(),modified(f.path()),UNIX_EPOCH).is_none());
        assert!(current(f.path(),None,UNIX_EPOCH).is_some());
    }

    #[test]
    fn session_id_matching_rejects_mismatched_and_accepts_legacy_logs(){
        assert!(matches_session("VietHoa entered (session=abc123)\n", "abc123"));
        assert!(!matches_session("VietHoa entered (session=old999)\n", "abc123"));
        assert!(matches_session("VietHoa entered at title base 0x140000000\n", "abc123"));
    }

    #[test]
    fn two_sessions_reject_stale_and_mismatched_logs_without_leaking_paths(){
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("mods")).unwrap();
        let log = root.join("mods/rinphetamin-VietHoa.log");

        let s1 = begin(root);
        // Wait past Windows' ~15.6 ms coarse NTFS mtime tick so LastWriteTime >= start.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(
            &log,
            format!("entered (session={s1})\ntext hook installed\n1 .gfx font(s) active\ntext hit #1\ngfx replaced:\n"),
        )
        .unwrap();
        let (id1, state1, report1) = summary(root);
        assert_eq!(id1, s1);
        assert_eq!(state1, "confirmed");
        assert!(!report1.contains(&root.display().to_string()));

        // Second session before DLL updates log must NOT inherit session 1's confirmed status.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let s2 = begin(root);
        let (id2, state2, _) = summary(root);
        assert_eq!(id2, s2);
        assert_eq!(state2, "unknown");

        // Fresh write carrying session 1's ID must be rejected as stale_ignored.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(
            &log,
            format!("entered (session={s1})\ntext hook installed\n1 .gfx font(s) active\ntext hit #1\ngfx replaced:\n"),
        )
        .unwrap();
        let (_, state2b, report2b) = summary(root);
        assert_eq!(state2b, "unknown");
        assert!(report2b.contains("stale_ignored=true"), "{report2b}");
    }
}

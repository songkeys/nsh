//! What a change of the shortcuts costs: instructions of one event and its
//! commit, for every kind of change. `COST=<part of a name>` only those;
//! `COST_LIST=1` prints the names. On Linux one scene runs under callgrind,
//! which counts `keys_measured` only.
use std::hint::black_box;

use nsh_core::{
    ApproxTextEngine, Core, EventKind, EventPayload, MountItem, NodeId, PayloadValue, ROOT_ID, Size,
    element::{Root, on_keys},
    geometry::px,
    prelude::*,
};

type Step = Box<dyn FnMut()>;

fn new_core() -> Core<ApproxTextEngine> {
    Core::new(ApproxTextEngine, Size::new(px(320.0), px(480.0)))
}

pub fn key(i: usize) -> String {
    // None that an OS keeps for itself (Command-H hides the app).
    let mods = ["mod+", "mod+shift+", "mod+alt+", "mod+alt+shift+", "ctrl+alt+", "ctrl+alt+shift+"];
    let key = &"abcdefgijklnoprstuvxyz0123456789"[i % 32..=i % 32];
    format!("{}{key}", mods[i / 32])
}

#[unsafe(no_mangle)]
#[inline(never)]
pub extern "Rust" fn keys_measured(step: &mut Step) {
    step()
}

/// Moves all code by `PAD` bytes, for another layout of the same program.
#[cfg(target_os = "macos")]
std::arch::global_asm!(concat!(".text\n.no_dead_strip _keys_pad\n_keys_pad:\n.space ", env!("PAD"), "\n"));

/// Instructions and cycles so far.
#[cfg(target_os = "macos")]
fn used() -> [u64; 2] {
    unsafe extern "C" {
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut u64) -> i32;
        fn getpid() -> i32;
    }
    let mut usage = [0u64; 64];
    // SAFETY: a buffer larger than rusage_info_v4 (4), of this process.
    assert_eq!(unsafe { proc_pid_rusage(getpid(), 4, usage.as_mut_ptr()) }, 0);
    [usage[2 + 29], usage[2 + 30]]
}

/// What is measured of steps that undo each other.
#[derive(Clone, Copy, PartialEq)]
enum What {
    /// Each step.
    Each,
    /// The first of two, the second of two.
    First,
    Second,
}

fn cost(name: &str, what: What, make: impl Fn() -> Step) {
    // `=` for the one of that very name.
    let only = std::env::var("COST").unwrap_or_default();
    if !only.strip_prefix('=').map_or(name.contains(&only), |only| name == only) {
        return;
    }
    if std::env::var("COST_LIST").is_ok() {
        println!("{name}");
        return;
    }
    // nshs compiles what has run 200 times, and its garbage collector runs
    // now and then: the mean of many.
    #[cfg(target_os = "macos")]
    let nshs = name.starts_with("nshs");
    #[cfg(target_os = "macos")]
    let (instances, warm, rounds) = match name {
        _ if name.contains(": a start") => (1, 2, 20),
        _ if nshs => (4, 300, 400),
        _ => (20, 10, 60),
    };
    // So many that a garbage collection more or less counts little. nshs
    // compiles the app at each start.
    #[cfg(not(target_os = "macos"))]
    let (instances, warm, rounds) = match name {
        _ if name.starts_with("nshs: a start") => (1, 2, 2),
        _ if name.contains(": a start") => (1, 10, 20),
        _ => (1, 10, 200),
    };
    let mut steps: Vec<Step> = (0..instances).map(|_| make()).collect();
    for step in &mut steps {
        (0..warm).for_each(|_| step());
        if what == What::Second {
            step();
        }
    }
    #[cfg(target_os = "macos")]
    let mut all = [Vec::new(), Vec::new()];
    for _ in 0..rounds {
        #[cfg(target_os = "macos")]
        let before = used();
        for step in &mut steps {
            keys_measured(step);
        }
        #[cfg(target_os = "macos")]
        for ((all, now), before) in all.iter_mut().zip(used()).zip(before) {
            all.push((now - before) / instances as u64);
        }
        if what != What::Each {
            steps.iter_mut().for_each(|step| step());
        }
    }
    // (How many: callgrind has the sum.)
    #[cfg(not(target_os = "macos"))]
    println!("COST {name} | {rounds}");
    #[cfg(target_os = "macos")]
    for (all, what) in all.iter_mut().zip(["COST", "CYCLES"]) {
        all.sort_unstable();
        let one = if nshs { all.iter().sum::<u64>() / all.len() as u64 } else { all[all.len() / 2] };
        println!("{what} {name} | {one}");
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Does {
    Nothing,
    /// The effect of the last one, of the first one, of all of them.
    Last,
    First,
    All,
    /// Each has an effect of its own.
    Each,
    /// One `on_keys` binds them all.
    Keys,
    /// Two pages with the same ones take turns.
    Swap,
    /// The same, each page with one `on_keys`.
    SwapKeys,
    /// A page with them comes or goes.
    Page,
    PageKeys,
    /// A view with an Escape comes or goes.
    Escape,
    /// An effect binds others each time.
    Others,
    /// An effect binds all but one, another one each time.
    AllButOne,
    /// Each has an effect of its own, which binds it every second time.
    EachGoes,
}

thread_local! {
    static SCENE: std::cell::Cell<(usize, Does)> = const { std::cell::Cell::new((0, Does::Nothing)) };
}

/// The keystrokes of an `on_keys`, static as the terminal's are.
fn table() -> &'static [&'static str] {
    static KEYS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| (0..192).map(|i| &*key(i).leak()).collect())
}

fn bind_all(n: usize, one: bool) {
    if one {
        on_keys(table()[..n].iter().copied(), Default::default(), |_| {});
    } else {
        for i in 0..n {
            on_key(&key(i), |_| {});
        }
    }
}

#[component]
fn Shortcuts() -> impl IntoElement {
    let (n, does) = SCENE.get();
    let count = signal(0);
    match does {
        Does::All => effect(move || {
            count.get();
            bind_all(n, false);
        }),
        Does::Keys => effect(move || {
            count.get();
            bind_all(n, true);
        }),
        Does::Others => effect(move || {
            let odd = count.get() % 2;
            for i in 0..n {
                on_key(&key(i + odd * n), |_| {});
            }
        }),
        Does::AllButOne => effect(move || {
            let out = count.get() % n;
            for i in (0..n).filter(|i| *i != out) {
                on_key(&key(i), |_| {});
            }
        }),
        Does::EachGoes => {
            for i in 0..n {
                effect(move || {
                    if count.get() % 2 == 1 {
                        on_key(&key(i), |_| {});
                    }
                });
            }
        }
        Does::Swap | Does::SwapKeys | Does::Page | Does::PageKeys => {}
        _ => {
            for i in 0..n {
                let again = match does {
                    Does::Last => i == n - 1,
                    Does::First => i == 0,
                    Does::Each => true,
                    _ => false,
                };
                if again {
                    effect(move || {
                        count.get();
                        on_key(&key(i), |_| {});
                    });
                } else {
                    on_key(&key(i), |_| {});
                }
            }
        }
    }
    let one = matches!(does, Does::SwapKeys | Does::PageKeys);
    let odd = move || count.get() % 2 == 1;
    let page = move || {
        bind_all(n, one);
        view()
    };
    let shown: AnyElement = match does {
        Does::Swap | Does::SwapKeys => when(odd, page).otherwise(page).into_element(),
        Does::Page | Does::PageKeys => when(odd, page).into_element(),
        Does::Escape => when(odd, || {
            on_key("escape", |_| {});
            view()
        })
        .into_element(),
        _ => view().into_element(),
    };
    view().on_press(move |_: &()| count.update(|c| *c += 1)).child(shown)
}

fn core_scene(n: usize, does: Does) -> (Core<ApproxTextEngine>, NodeId, Option<u32>) {
    SCENE.set((n, does));
    let mut core = new_core();
    core.mount_root(&Root::new::<Shortcuts>(|| ()));
    let batch = core.commit().unwrap();
    let host = batch.items.iter().find_map(|i| match i {
        MountItem::Insert { parent: ROOT_ID, child, .. } => Some(*child),
        _ => None,
    });
    let last = batch.items.iter().find_map(|i| match i {
        MountItem::Keymap(k) => k.bindings().last().map(|b| b.id),
        _ => None,
    });
    (core, host.expect("the root's host is in the root view"), last)
}

fn rust() {
    use {Does::*, What::*};
    for (name, n, does, what) in [
        ("rust: a press that binds nothing, beside 20", 20, Nothing, What::Each),
        ("rust: the only one bound again", 1, Last, What::Each),
        ("rust: one of 20 bound again", 20, Last, What::Each),
        ("rust: one of 120 bound again", 120, Last, What::Each),
        ("rust: the first of 120 bound again", 120, Does::First, What::Each),
        ("rust: all of 20 bound again", 20, All, What::Each),
        ("rust: all of 120 bound again", 120, All, What::Each),
        ("rust: 6 bound again, each in its effect", 6, Does::Each, What::Each),
        ("rust: 120 bound again, each in its effect", 120, Does::Each, What::Each),
        ("rust: the 20 of an on_keys bound again", 20, Keys, What::Each),
        ("rust: the 150 of an on_keys bound again", 150, Keys, What::Each),
        ("rust: an effect binds 20 others", 20, Others, What::Each),
        ("rust: an effect binds 90 others", 90, Others, What::Each),
        ("rust: an effect binds all but one of 20", 20, AllButOne, What::Each),
        ("rust: an effect binds all but one of 120", 120, AllButOne, What::Each),
        ("rust: 1 comes, in its effect", 1, EachGoes, What::First),
        ("rust: 1 goes, in its effect", 1, EachGoes, Second),
        ("rust: 8 come, each in its effect", 8, EachGoes, What::First),
        ("rust: 8 go, each in its effect", 8, EachGoes, Second),
        ("rust: 20 come, each in its effect", 20, EachGoes, What::First),
        ("rust: 20 go, each in its effect", 20, EachGoes, Second),
        ("rust: a page takes over the only one", 1, Swap, What::Each),
        ("rust: a page takes over 20", 20, Swap, What::Each),
        ("rust: a page takes over 120", 120, Swap, What::Each),
        ("rust: a page takes over the 20 of an on_keys", 20, SwapKeys, What::Each),
        ("rust: a page takes over the 150 of an on_keys", 150, SwapKeys, What::Each),
        ("rust: 20 come", 20, Page, What::First),
        ("rust: 20 go", 20, Page, Second),
        ("rust: 120 come", 120, Page, What::First),
        ("rust: 120 go", 120, Page, Second),
        ("rust: the 20 of an on_keys come", 20, PageKeys, What::First),
        ("rust: the 20 of an on_keys go", 20, PageKeys, Second),
        ("rust: the 150 of an on_keys come", 150, PageKeys, What::First),
        ("rust: the 150 of an on_keys go", 150, PageKeys, Second),
        ("rust: an Escape comes, alone", 0, Escape, What::First),
        ("rust: an Escape goes, alone", 0, Escape, Second),
        ("rust: an Escape comes beside 20", 20, Escape, What::First),
        ("rust: an Escape goes beside 20", 20, Escape, Second),
        ("rust: an Escape comes beside 120", 120, Escape, What::First),
        ("rust: an Escape goes beside 120", 120, Escape, Second),
    ] {
        cost(name, what, || {
            let (mut core, host, _) = core_scene(n, does);
            Box::new(move || {
                assert!(core.component_event(host, EventKind::Press, &EventPayload::None));
                black_box(core.commit());
            })
        });
    }
    for (name, n) in [("rust: a key, the last of 20", 20), ("rust: a key, the last of 120", 120)] {
        cost(name, What::Each, || {
            let (mut core, _, last) = core_scene(n, Nothing);
            let id = last.expect("a table");
            Box::new(move || {
                let mut key = EventPayload::Value(PayloadValue::Number(f64::from(id)));
                let root = core.event_target(ROOT_ID, EventKind::KeyCommand, &mut key);
                assert!(core.component_event(root, EventKind::KeyCommand, &key));
                black_box(core.commit());
            })
        });
    }
    cost("rust: ten keys, the only one", What::Each, || {
        let (mut core, _, last) = core_scene(1, Nothing);
        let id = last.expect("a table");
        Box::new(move || {
            for _ in 0..10 {
                let key = EventPayload::Value(PayloadValue::Number(f64::from(id)));
                assert!(core.component_event(ROOT_ID, EventKind::KeyCommand, &key));
            }
        })
    });
    for (name, n) in [("rust: a start with 20", 20), ("rust: a start with 120", 120)] {
        cost(name, What::Each, || {
            Box::new(move || {
                black_box(core_scene(n, Nothing));
            })
        });
    }
}

/// An app in JS: F1 counts, and with that the scene changes.
fn source(n: usize, does: &str) -> String {
    let keys: Vec<String> = (0..n).map(key).collect();
    let others: Vec<String> = (n..2 * n).map(|i| if does == "others" { key(i) } else { String::new() }).collect();
    let actions = does.starts_with("action");
    let load = if actions {
        let pairs: Vec<String> = keys.iter().enumerate().map(|(i, k)| format!("{k:?}: \"app::A{i}\"")).collect();
        format!("keymap.load([{{ bindings: {{ {} }} }}]);", pairs.join(", "))
    } else {
        String::new()
    };
    format!(
        r#"import {{ effect, keymap, signal }} from "nsh";
const keys/*: string[]*/ = {keys:?};
const others/*: string[]*/ = {others:?};
const does/*: string*/ = {does:?};
const n/*: number*/ = keys.length;
const count = signal(0);
const nothing = ()/*: void*/ => {{}};
const all/*: Record<string, () => void>*/ = {{}};
for (const key of keys) all[key] = nothing;
{load}
keymap.bind("f1", ()/*: void*/ => {{ count.set(count() + 1); }});
if (does === "effects") effect(() => {{ count(); for (let i = 0; i < n; i++) effect(nothing); }});
else if (does === "all") effect(() => {{ count(); for (const key of keys) keymap.bind(key, nothing); }});
else if (does === "others") effect(() => {{ const from = count() % 2 === 1 ? others : keys; for (const key of from) keymap.bind(key, nothing); }});
else if (does === "object") effect(() => {{ count(); keymap.bind(all); }});
else if (does === "swap") effect(() => {{ count(); effect(() => {{ for (const key of keys) keymap.bind(key, nothing); }}); }});
else if (does === "swapobject") effect(() => {{ count(); effect(() => {{ keymap.bind(all); }}); }});
else if (does === "page") effect(() => {{ if (count() % 2 === 1) for (const key of keys) keymap.bind(key, nothing); }});
else if (does === "pageobject") effect(() => {{ if (count() % 2 === 1) keymap.bind(all); }});
else if (does === "all but one") effect(() => {{ const out = count() % n; for (let i = 0; i < n; i++) if (i !== out) keymap.bind(keys[i], nothing); }});
else if (does === "each goes") for (const key of keys) effect(() => {{ if (count() % 2 === 1) keymap.bind(key, nothing); }});
else if (does.startsWith("action")) {{
  for (let i = does === "action one" ? 1 : does === "action none" ? n : 0; i < n; i++) keymap.onAction("app::A" + i, nothing);
  if (does === "action one") effect(() => {{ if (count() % 2 === 1) keymap.onAction("app::A0", nothing); }});
  if (does === "action again") effect(() => {{ count(); keymap.onAction("app::A0", nothing); }});
  if (does === "action bound again") effect(() => {{ count(); keymap.bind("tab", nothing); }});
  if (does === "action key") effect(() => {{ keymap.bind("f5", count() % 2 === 1 ? "app::A0" : "app::A1"); }});
}} else for (let i = 0; i < n; i++) {{
  const key = keys[i];
  if (does === "each" || (does === "last" && i === n - 1)) effect(() => {{ count(); keymap.bind(key, nothing); }});
  else keymap.bind(key, nothing);
}}
if (does.endsWith("escape")) effect(() => {{ if (count() % 2 === 1) keymap.bind("escape", nothing); }});
"#
    )
}

/// The change with each step of an app in JS, by its first binding's id.
type App = fn(&str) -> Box<dyn FnMut(u32)>;

#[cfg(feature = "js")]
fn js_app(source: &str) -> Box<dyn FnMut(u32)> {
    let host = nsh_js::Host::new().unwrap();
    let source = source.replace("/*", "\u{1}").split('\u{1}').enumerate().map(|(i, part)| match part.split_once("*/") {
        Some((_, rest)) if i > 0 => rest.to_owned(),
        _ => part.to_owned(),
    }).collect::<String>();
    host.eval_source(&source).unwrap();
    let mut core = new_core();
    Box::new(move |id| {
        if id > 0 {
            let id = EventPayload::Value(PayloadValue::Number(f64::from(id)));
            host.dispatch_event(ROOT_ID, EventKind::KeyCommand, &id);
        }
        for op in host.take_ops().ops {
            core.apply(op).unwrap();
        }
        black_box(core.commit());
    })
}

#[cfg(feature = "nshs")]
fn nshs_app(source: &str) -> Box<dyn FnMut(u32)> {
    let source = source.replace("/*", "").replace("*/", "");
    let env = nsh_core::platform::Environment::default();
    let mut app = match nsh_nshs::App::start_with("Keys.tsx", &source, &[], &env) {
        Ok(app) => app,
        Err(e) => panic!("{e}"),
    };
    let mut core = new_core();
    let mut ops = Vec::new();
    Box::new(move |id| {
        if id > 0 {
            let id = EventPayload::Value(PayloadValue::Number(f64::from(id)));
            app.dispatch_event(ROOT_ID, EventKind::KeyCommand, &id);
        }
        app.take_ops(&mut ops);
        for op in ops.drain(..) {
            core.apply(op).unwrap();
        }
        black_box(core.commit());
    })
}

fn scripts(runtime: &str, start: App) {
    use What::*;
    for (name, n, does, what) in [
        ("a key that binds nothing, beside 20", 20, "nothing", Each),
        ("100 effects that bind nothing", 100, "effects", Each),
        ("the only one bound again", 1, "last", Each),
        ("one of 20 bound again", 20, "last", Each),
        ("one of 120 bound again", 120, "last", Each),
        ("all of 20 bound again", 20, "all", Each),
        ("all of 120 bound again", 120, "all", Each),
        ("6 bound again, each in its effect", 6, "each", Each),
        ("120 bound again, each in its effect", 120, "each", Each),
        ("an object of 20 bound again", 20, "object", Each),
        ("an object of 120 bound again", 120, "object", Each),
        ("an effect binds 20 others", 20, "others", Each),
        ("an effect binds 90 others", 90, "others", Each),
        ("an effect binds all but one of 20", 20, "all but one", Each),
        ("an effect binds all but one of 120", 120, "all but one", Each),
        ("60 bound again, each in its effect", 60, "each", Each),
        ("1 comes, in its effect", 1, "each goes", First),
        ("1 goes, in its effect", 1, "each goes", Second),
        ("8 come, each in its effect", 8, "each goes", First),
        ("8 go, each in its effect", 8, "each goes", Second),
        ("20 come, each in its effect", 20, "each goes", First),
        ("20 go, each in its effect", 20, "each goes", Second),
        ("120 come, each in its effect", 120, "each goes", First),
        ("120 go, each in its effect", 120, "each goes", Second),
        ("another owner takes over the only one", 1, "swap", Each),
        ("another owner takes over 20", 20, "swap", Each),
        ("another owner takes over 120", 120, "swap", Each),
        ("another owner takes over an object of 20", 20, "swapobject", Each),
        ("another owner takes over an object of 120", 120, "swapobject", Each),
        ("20 come", 20, "page", First),
        ("20 go", 20, "page", Second),
        ("120 come", 120, "page", First),
        ("120 go", 120, "page", Second),
        ("an object of 20 comes", 20, "pageobject", First),
        ("an object of 20 goes", 20, "pageobject", Second),
        ("an object of 120 comes", 120, "pageobject", First),
        ("an object of 120 goes", 120, "pageobject", Second),
        ("an Escape comes beside 20", 20, "escape", First),
        ("an Escape goes beside 20", 20, "escape", Second),
        ("an Escape comes beside 120", 120, "escape", First),
        ("an Escape goes beside 120", 120, "escape", Second),
        ("an Escape comes beside 20 actions", 20, "action escape", First),
        ("an Escape goes beside 20 actions", 20, "action escape", Second),
        ("an Escape comes beside 120 actions", 120, "action escape", First),
        ("an Escape goes beside 120 actions", 120, "action escape", Second),
        ("one bound again beside 20 actions", 20, "action bound again", Each),
        ("one bound again beside 120 actions", 120, "action bound again", Each),
        ("one of 20 actions comes", 20, "action one", First),
        ("one of 20 actions goes", 20, "action one", Second),
        ("one of 120 actions comes", 120, "action one", First),
        ("one of 120 actions goes", 120, "action one", Second),
        ("one of 20 actions handled again", 20, "action again", Each),
        ("one of 120 actions handled again", 120, "action again", Each),
        ("F5 runs another of 20 actions", 20, "action key", Each),
        ("F5 runs another of 120 actions", 120, "action key", Each),
    ] {
        cost(&format!("{runtime}: {name}"), what, || {
            let mut app = start(&source(n, does));
            app(0);
            Box::new(move || app(1))
        });
    }
    for (name, n, does) in [
        ("a start with 20", 20, "nothing"),
        ("a start with 120", 120, "nothing"),
        ("a start with 20 actions", 20, "action"),
        ("a start with 120 actions", 120, "action"),
        ("a start with 20 actions, none handled", 20, "action none"),
        ("a start with 120 actions, none handled", 120, "action none"),
    ] {
        let source = source(n, does);
        cost(&format!("{runtime}: {name}"), What::Each, || {
            let source = source.clone();
            Box::new(move || start(&source)(0))
        });
    }
}

fn main() {
    rust();
    #[cfg(feature = "js")]
    scripts("js", js_app);
    #[cfg(feature = "nshs")]
    scripts("nshs", nshs_app);
    #[cfg(not(any(feature = "js", feature = "nshs")))]
    let _ = scripts;
}

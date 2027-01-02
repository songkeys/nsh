//! Keyboard shortcuts of views ([`super::on_key`]; TS: `keymap.bind`).
//!
//! The platform matches keys against the surface's one table (the root's
//! `Prop::Keymap`) and reports a match with the root's `KeyCommand` event.
//! The core makes that table of JS's bindings and the views', and runs a
//! view's handler itself; the others go to JS. Views' binding ids start at
//! [`FIRST_ID`], above any JS gives, so the two never meet. A view's
//! binding of typed characters ([`super::on_key_char`]) is in the table's
//! own list ([`crate::keymap::Keymap::find_typed`]); the platform reports
//! it with its id and the text.

use std::rc::Rc;

use crate::keymap::{KeyBinding, Undone};

/// A view's shortcut handler: it gets the keystroke as written.
pub(crate) type KeyHandler = Rc<dyn Fn(&str)>;

/// The first id of a view's binding.
pub(crate) const FIRST_ID: u32 = 1 << 31;

/// A view's binding: what the platform matches, the keystroke as written
/// (what the handler gets), the handler and the window it was bound in.
pub(crate) struct ViewKey {
    pub(crate) binding: KeyBinding,
    /// The dialog root of the Rust `window()` whose tree bound it; `None`
    /// outside one, also in a window JS opened (the window is then where
    /// its owner's component is: [`ViewKeys::bindings`]).
    pub(crate) window: Option<super::ElementRef>,
    /// It is the app's (`KeyScope::App`): every window's, wherever it is
    /// bound; `window` is not resolved.
    pub(crate) app: bool,
    /// The owner it was bound under.
    pub(crate) owner: super::Owner,
    pub(crate) text: Rc<str>,
    /// None once it is undone: the rest stays in the list for the turn.
    pub(crate) handler: Option<KeyHandler>,
    /// It takes typed characters ([`super::on_key_char`]), not its
    /// keystroke; its handler gets the text typed.
    pub(crate) typed: bool,
    /// The turn it was bound in ([`ViewKeys::turn`]).
    made: u32,
}

/// Who bound a view's shortcut and where it fires: its owner, its window,
/// whether it is the app's and whether it takes typed characters.
type By = (super::Owner, Option<super::ElementRef>, bool, bool);

impl ViewKey {
    fn by(&self) -> By {
        (self.owner, self.window, self.app, self.typed)
    }
}

/// The views' bindings, oldest first (the newest that may fire wins).
#[derive(Default)]
pub(crate) struct ViewKeys {
    next: u32,
    /// With those undone in this turn, which have no handler.
    pub(crate) list: Vec<ViewKey>,
    /// How many of `list` are undone.
    gone: usize,
    /// The list changed since the core last made the table.
    pub(crate) changed: bool,
    /// The tree topology changed while bindings exist; re-check attached owners.
    pub(crate) tree_changed: bool,
    /// The last table left out a binding whose window was not mounted
    /// yet: the core makes it again once it is.
    pub(crate) unplaced: bool,
    /// Distinct component hosts that own active view keys and their last
    /// resolved window (`None` when detached from the live tree).
    host_windows: Vec<(crate::NodeId, Option<crate::NodeId>)>,
    /// How many [`super::suspend_shortcuts`] hold the app's shortcuts off:
    /// while any does, the table keeps only the overlays' Escape.
    pub(crate) suspended: u32,
    /// The number of the turn ([`Self::end_turn`]).
    turn: u32,
    /// Those undone in the last turns.
    undone: Undone<By>,
}

impl ViewKeys {
    /// Adds a binding; its id.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add(
        &mut self,
        make: impl FnOnce(u32) -> KeyBinding,
        text: Rc<str>,
        handler: KeyHandler,
        window: Option<super::ElementRef>,
        app: bool,
        owner: super::Owner,
        typed: bool,
    ) -> u32 {
        let id = FIRST_ID + self.next;
        self.next += 1;
        self.list.push(ViewKey {
            binding: make(id),
            text,
            handler: Some(handler),
            window,
            app,
            owner,
            typed,
            made: self.turn,
        });
        self.changed = true;
        id
    }

    /// Whether none is bound now.
    pub(crate) fn is_empty(&self) -> bool {
        self.list.len() == self.gone
    }

    /// Where binding `id` is in the list, unless it is undone.
    fn at(&self, id: u32) -> Option<usize> {
        // Ids only grow, so the list is in their order.
        let at = self.list.binary_search_by_key(&id, |k| k.binding.id).ok()?;
        self.list[at].handler.is_some().then_some(at)
    }

    /// Removes the bindings with ids from `first` up to `end`, in one pass
    /// over the list; returns their handlers so they are dropped outside the
    /// borrow.
    pub(crate) fn remove_range(&mut self, first: u32, end: u32) -> Vec<Option<KeyHandler>> {
        self.take_undone();
        // Ids only grow, so the list is in their order.
        let from = self.list.partition_point(|k| k.binding.id < first);
        let to = self.list.partition_point(|k| k.binding.id < end);
        self.changed |= from < to;
        self.list.drain(from..to).map(|k| k.handler).collect()
    }

    /// Updates `pass_through` on binding `id` in place without changing its id.
    pub(crate) fn set_pass_through(&mut self, id: u32, pass_through: bool) {
        if let Some(at) = self.at(id)
            && self.list[at].binding.pass_through != pass_through
        {
            self.list[at].binding.pass_through = pass_through;
            self.changed = true;
        }
    }

    /// Undoes binding `id`; returns its handler so it is dropped outside the
    /// borrow (it may own what removes others).
    pub(crate) fn remove(&mut self, id: u32) -> Option<KeyHandler> {
        let at = self.at(id)?;
        self.gone += 1;
        self.changed = true;
        self.list[at].handler.take()
    }

    /// Ends the turn, as the core makes the next table: what is bound until
    /// here is in it.
    pub(crate) fn end_turn(&mut self) {
        if self.is_empty() {
            // None was made in place of those undone.
            self.list.clear();
            self.gone = 0;
        }
        self.take_undone();
        self.turn = self.turn.wrapping_add(1);
    }

    /// Takes those undone in this turn out of the list, in one pass however
    /// many they are, and notes them.
    fn take_undone(&mut self) {
        if self.gone == 0 {
            return;
        }
        self.gone = 0;
        let (undone, turn) = (&mut self.undone, self.turn);
        self.list.retain(|k| {
            let bound = k.handler.is_some();
            if !bound {
                undone.push(k.binding, k.by(), k.made, turn);
            }
            bound
        });
    }

    /// The bindings as the platform matches them, each in its window's
    /// root node; those of a window not mounted yet are left out (and
    /// [`Self::unplaced`] set). One bound outside a window's own context
    /// is in the window `owner_host_window` gives for its owner: the keys of a
    /// component JS placed in a window are that window's, and follow it to
    /// the next one JS shows it in. One whose owner resolves to
    /// [`crate::ROOT_ID`] is app-wide, as a binding made in the app root in JS
    /// is; one whose owner resolves to `None` belongs to a detached host and is
    /// omitted until re-attached. Those of typed characters
    /// ([`ViewKey::typed`]) come second.
    /// On a `desktop` OS the keys of the main window's focus
    /// ([`KeyBinding::for_focus`]) stay in that window. Elsewhere there is
    /// one window, and an Android dialog matches its keys by its own id.
    pub(crate) fn bindings(
        &mut self,
        desktop: bool,
        mut owner_host_window: impl FnMut(
            super::Owner,
        ) -> (Option<crate::NodeId>, Option<crate::NodeId>),
    ) -> (Vec<KeyBinding>, Vec<KeyBinding>) {
        self.take_undone();
        let mut unplaced = false;
        // Bindings share a few owners (a component's effect binds many):
        // each is looked up once.
        let mut known: Vec<(super::Owner, Option<crate::NodeId>)> = Vec::new();
        let mut hosts: Vec<(crate::NodeId, Option<crate::NodeId>)> = Vec::new();
        let mut resolve_owner = |owner: super::Owner| -> Option<crate::NodeId> {
            if let Some(&(_, window)) = known.iter().find(|(o, _)| *o == owner) {
                return window;
            }
            let (host, window) = owner_host_window(owner);
            known.push((owner, window));
            if let Some(host) = host
                && !hosts.iter().any(|&(h, _)| h == host)
            {
                hosts.push((host, window));
            }
            window
        };
        let (mut keys, mut typed) = (Vec::with_capacity(self.list.len()), Vec::new());
        for k in &self.list {
            // A component host detached from the tree (`Op::Remove` before
            // `Op::Release`) must not keep active shortcuts in any window.
            let Some(owner_window) = resolve_owner(k.owner) else {
                continue;
            };
            let window = match k.window {
                None => owner_window,
                Some(element) => match element.node() {
                    Some(node) => node,
                    None => {
                        unplaced = true;
                        continue;
                    }
                },
            };
            // The focus in the main window stays while another window has
            // the keyboard, whose keys are not that focus' own.
            let everywhere = k.app || window == crate::ROOT_ID && !(desktop && k.binding.for_focus);
            let list = if k.typed { &mut typed } else { &mut keys };
            list.push(match everywhere {
                true => k.binding,
                false => k.binding.in_window(window),
            });
        }
        self.unplaced = unplaced;
        self.host_windows = hosts;
        (keys, typed)
    }

    /// Clears cached host-window resolutions when no view keys are active.
    pub(crate) fn clear_host_windows(&mut self) {
        self.host_windows.clear();
    }

    /// Whether any active view keys belong to a component host whose tree
    /// attachment or window can change on `Op::Insert` / `Op::Remove`.
    pub(crate) fn has_tracked_hosts(&self) -> bool {
        !self.host_windows.is_empty()
    }

    /// Whether `host` owns active view keys.
    pub(crate) fn tracks_host(&self, host: crate::NodeId) -> bool {
        self.host_windows.iter().any(|&(h, _)| h == host)
    }

    /// Whether any tracked component host's attached window state changed since
    /// the last [`Self::bindings`] call (for example, detached via `Op::Remove`
    /// before `Op::Release`, re-inserted via `Op::Insert`, or moved across
    /// windows).
    pub(crate) fn hosts_changed(
        &self,
        mut window_of_host: impl FnMut(crate::NodeId) -> Option<crate::NodeId>,
    ) -> bool {
        self.host_windows
            .iter()
            .any(|&(host, last)| window_of_host(host) != last)
    }

    /// The binding a key the platform matched as `id` is for: that one, or the
    /// one bound in its place while the key was on its way.
    pub(crate) fn matched(&mut self, id: u32) -> Option<&ViewKey> {
        let at = match self.at(id) {
            Some(at) => at,
            None => self.instead(id)?,
        };
        Some(&self.list[at])
    }

    /// Where the one bound in place of `id`, which is gone, is in the list.
    #[cold]
    fn instead(&mut self, id: u32) -> Option<usize> {
        self.take_undone();
        let keys = self.list.iter().map(|k| (k.binding, k.by(), k.made));
        let id = self.undone.instead(id, keys)?;
        self.at(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::{Keystroke, When};

    #[test]
    fn set_pass_through_updates_in_place_without_changing_id() {
        let runtime = crate::element::Runtime::default();
        let _entered = runtime.enter();
        let (owner, ()) = crate::element::create_root(|| ());
        let key = Keystroke::parse_with("ctrl+c", false).unwrap();
        let mut keys = ViewKeys::default();
        let id = keys.add(
            |id| KeyBinding::new(id, key, When::Always, false).passing_through(true),
            Rc::from("ctrl+c"),
            Rc::new(|_| {}),
            None,
            false,
            owner,
            false,
        );
        keys.changed = false;

        // Setting the same pass_through value leaves changed untouched.
        keys.set_pass_through(id, true);
        assert!(!keys.changed);

        // Flipping pass_through marks changed while preserving id and handler.
        keys.set_pass_through(id, false);
        assert!(keys.changed);
        assert!(keys.matched(id).is_some());
        let (published, _) = keys.bindings(false, |_| (Some(1), Some(crate::ROOT_ID)));
        assert_eq!(published.len(), 1);
        assert_eq!(published[0].id, id);
        assert!(!published[0].pass_through);

        // Removing and re-adding allocates a fresh id.
        assert!(keys.remove(id).is_some());
        let id2 = keys.add(
            |id| KeyBinding::new(id, key, When::Always, false),
            Rc::from("ctrl+c"),
            Rc::new(|_| {}),
            None,
            false,
            owner,
            false,
        );
        assert_ne!(id2, id);
        owner.dispose();
    }

    #[test]
    fn a_range_of_ids_is_removed_and_no_other() {
        let runtime = crate::element::Runtime::default();
        let _entered = runtime.enter();
        let (owner, ()) = crate::element::create_root(|| ());
        let key = Keystroke::parse_with("f1", false).unwrap();
        let mut keys = ViewKeys::default();
        let ids: Vec<u32> = (0..5)
            .map(|_| {
                keys.add(
                    |id| KeyBinding::new(id, key, When::Always, false),
                    Rc::from("f1"),
                    Rc::new(|_| {}),
                    None,
                    false,
                    owner,
                    false,
                )
            })
            .collect();
        // One of them is gone already.
        assert!(keys.remove(ids[2]).is_some());
        keys.changed = false;
        let removed = keys.remove_range(ids[1], ids[3] + 1);
        assert_eq!(removed.len(), 2);
        assert!(keys.changed);
        let left: Vec<u32> = keys.list.iter().map(|k| k.binding.id).collect();
        assert_eq!(left, [ids[0], ids[4]]);
        // Nothing left of it: nothing changes.
        keys.changed = false;
        assert!(keys.remove_range(ids[1], ids[3] + 1).is_empty());
        assert!(!keys.changed);
        owner.dispose();
    }

    #[test]
    fn the_keys_of_the_main_windows_focus_stay_in_it_on_a_desktop() {
        use crate::keymap::{KeyFocus, KeyMatch, Keymap};
        let runtime = crate::element::Runtime::default();
        let _entered = runtime.enter();
        let (owner, ()) = crate::element::create_root(|| ());
        let key = Keystroke::parse_with("backspace", false).unwrap();
        let fires = |for_focus: bool, desktop: bool, window: crate::NodeId| {
            let mut keys = ViewKeys::default();
            keys.add(
                |id| KeyBinding::new(id, key, When::Always, false).focus_keys(for_focus),
                Rc::from("backspace"),
                Rc::new(|_| {}),
                None,
                false,
                owner,
                false,
            );
            let (published, _) = keys.bindings(desktop, |_| (Some(1), Some(crate::ROOT_ID)));
            let found = Keymap::new(published).find_with(window, key, KeyFocus::default(), false);
            matches!(found, KeyMatch::Fire(_))
        };
        let other = crate::ROOT_ID + 7;
        assert!(fires(true, true, crate::ROOT_ID));
        assert!(!fires(true, true, other));
        // Any other binding of the main window is the app's.
        assert!(fires(false, true, other));
        // An Android dialog's keys come with the dialog's id.
        assert!(fires(true, false, other));
        owner.dispose();
    }
}

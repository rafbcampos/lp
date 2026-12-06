use crate::editor::{Editor, Output};
use crate::host::HostResponse;
use crate::protocol::{Action, Event};

#[derive(Debug)]
pub struct Paced {
    editor: Editor,
    waiting: Option<Action>,
}

fn continues(action: &Action, waiting: &Action) -> bool {
    let same_knob = match (action, waiting) {
        (Action::SetParam { address, .. }, Action::SetParam { address: turned, .. }) => {
            address == turned
        }
        (Action::SetTempo { .. }, Action::SetTempo { .. }) => true,
        (
            Action::SetInsertWet { chain, slot, .. },
            Action::SetInsertWet { chain: turned, slot: at, .. },
        ) => (chain, slot) == (turned, at),
        _ => false,
    };
    same_knob && action.gesture().is_some() && action.gesture() == waiting.gesture()
}

fn can_wait(action: &Action) -> bool {
    continues(action, action)
}

impl Output {
    fn then(mut self, mut next: Self) -> Self {
        self.events.append(&mut next.events);
        self.engine_commands.append(&mut next.engine_commands);
        self.host_requests.append(&mut next.host_requests);
        self
    }
}

impl Paced {
    #[must_use]
    pub fn new(editor: Editor) -> Self {
        Self { editor, waiting: None }
    }

    #[must_use]
    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    #[must_use]
    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    pub fn settle(&mut self) -> Output {
        self.waiting.take().map_or_else(Output::default, |action| self.editor.dispatch(action))
    }

    pub fn dispatch(&mut self, action: Action, deliver: &mut impl FnMut(Output)) {
        let continued = self.waiting.as_ref().is_some_and(|waiting| continues(&action, waiting));
        if !continued {
            deliver(self.settle());
        }
        let heard = self.editor.fast_path(&action);
        let waits = !heard.is_empty() && can_wait(&action);
        if !waits {
            deliver(self.settle());
        }
        deliver(Output { engine_commands: heard, ..Output::default() });
        if waits {
            self.waiting = Some(action);
        } else {
            deliver(self.editor.dispatch(action));
        }
    }

    pub fn dispatch_json(&mut self, json: &str, deliver: &mut impl FnMut(Output)) {
        if let Ok(action) = serde_json::from_str(json) {
            self.dispatch(action, deliver);
        } else {
            deliver(self.settle());
            deliver(self.editor.dispatch_json(json));
        }
    }

    pub fn engine_reply(&mut self, records: &[u8]) -> Output {
        self.settle().then(self.editor.engine_reply(records))
    }

    pub fn host_response(&mut self, response: HostResponse) -> Output {
        self.settle().then(self.editor.host_response(response))
    }

    pub fn state(&mut self) -> (Output, Vec<Event>) {
        (self.settle(), self.editor.state())
    }
}

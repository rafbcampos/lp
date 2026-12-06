use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::contract::{LINK_INSTRUCTIONS, LINK_PAIRING};
use crate::protocol::{Action, Event, TurnId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    Status,
    DescribeActions,
    ReadState,
    Act,
    Show,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct ToolText {
    pub tool: Tool,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct BridgeTexts {
    pub instructions: String,
    pub pairing: String,
    pub tools: Vec<ToolText>,
}

#[must_use]
pub fn bridge_texts() -> BridgeTexts {
    let tools = Tool::ALL
        .iter()
        .map(|tool| ToolText { tool: *tool, description: tool.description().to_owned() })
        .collect();
    BridgeTexts {
        instructions: LINK_INSTRUCTIONS.to_owned(),
        pairing: LINK_PAIRING.to_owned(),
        tools,
    }
}

#[must_use]
pub fn is_news(event: &Event) -> bool {
    match event {
        Event::Approval { .. } => true,
        Event::Rejected(rejected) => rejected.turn.is_some(),
        _ => false,
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
pub struct CallId(pub u32);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeMessage {
    Act { call: CallId, actions: Vec<Action> },
    ReadState { call: CallId },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AppMessage {
    Acted { call: CallId, turn: TurnId, events: Vec<Event> },
    State { call: CallId, events: Vec<Event> },
    News { events: Vec<Event> },
    Unreadable,
}

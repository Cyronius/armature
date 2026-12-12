/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::num::Finite;
use script_bindings::reflector::{Reflector, reflect_dom_object};
use servo_media::webrtc::StatsEntry;

use crate::dom::bindings::codegen::Bindings::RTCStatsBinding::RTCStatsMethods;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::globalscope::GlobalScope;

#[dom_struct]
pub(crate) struct RTCStats {
    reflector: Reflector,
    type_: DOMString,
    id: DOMString,
    timestamp: f64,
}

impl RTCStats {
    fn new_inherited(entry: &StatsEntry) -> RTCStats {
        RTCStats {
            reflector: Reflector::new(),
            type_: entry.type_.clone().into(),
            id: entry.id.clone().into(),
            timestamp: entry.timestamp,
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        entry: &StatsEntry,
    ) -> DomRoot<RTCStats> {
        reflect_dom_object(cx, Box::new(RTCStats::new_inherited(entry)), global)
    }
}

impl RTCStatsMethods<crate::DomTypeHolder> for RTCStats {
    /// <https://www.w3.org/TR/webrtc-stats/#dom-rtcstats-type>
    fn Type(&self) -> DOMString {
        self.type_.clone()
    }

    /// <https://www.w3.org/TR/webrtc-stats/#dom-rtcstats-id>
    fn Id(&self) -> DOMString {
        self.id.clone()
    }

    /// <https://www.w3.org/TR/webrtc-stats/#dom-rtcstats-timestamp>
    fn Timestamp(&self) -> Finite<f64> {
        Finite::new(self.timestamp).unwrap_or_else(|| Finite::new(0.0).unwrap())
    }
}

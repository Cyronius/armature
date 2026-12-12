/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use indexmap::IndexMap;
use js::context::JSContext;
use script_bindings::cell::DomRefCell;
use script_bindings::like::Maplike;
use script_bindings::reflector::{Reflector, reflect_dom_object};
use servo_media::webrtc::StatsEntry;

use crate::dom::bindings::codegen::Bindings::RTCStatsReportBinding::RTCStatsReportMethods;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::globalscope::GlobalScope;
use crate::dom::rtcstats::RTCStats;
use crate::maplike;

/// <https://www.w3.org/TR/webrtc-stats/#rtcstatsreport-interface>
#[dom_struct]
pub(crate) struct RTCStatsReport {
    reflector: Reflector,
    #[custom_trace]
    internal: DomRefCell<IndexMap<DOMString, DomRoot<RTCStats>>>,
}

impl RTCStatsReport {
    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        entries: Vec<StatsEntry>,
    ) -> DomRoot<RTCStatsReport> {
        let mut map = IndexMap::new();
        for entry in &entries {
            map.insert(entry.id.clone().into(), RTCStats::new(cx, global, entry));
        }
        reflect_dom_object(
            cx,
            Box::new(RTCStatsReport {
                reflector: Reflector::new(),
                internal: DomRefCell::new(map),
            }),
            global,
        )
    }
}

impl Maplike for RTCStatsReport {
    type Key = DOMString;
    type Value = DomRoot<RTCStats>;

    maplike!(self, internal);
}

impl RTCStatsReportMethods<crate::DomTypeHolder> for RTCStatsReport {
    fn Size(&self) -> u32 {
        self.internal.borrow().len() as u32
    }
}

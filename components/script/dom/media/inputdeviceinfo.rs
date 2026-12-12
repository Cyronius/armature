/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::reflector::reflect_dom_object;
use servo_media::streams::device_monitor::MediaDeviceKind as ServoMediaDeviceKind;

use crate::conversions::Convert;
use crate::dom::bindings::codegen::Bindings::MediaDeviceInfoBinding::InputDeviceInfoMethods;
use crate::dom::bindings::root::DomRoot;
use crate::dom::globalscope::GlobalScope;
use crate::dom::mediadeviceinfo::MediaDeviceInfo;

#[dom_struct]
pub(crate) struct InputDeviceInfo {
    mediadeviceinfo: MediaDeviceInfo,
}

impl InputDeviceInfo {
    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        device_id: &str,
        kind: ServoMediaDeviceKind,
        label: &str,
        group_id: &str,
    ) -> DomRoot<InputDeviceInfo> {
        reflect_dom_object(
            cx,
            Box::new(InputDeviceInfo {
                mediadeviceinfo: MediaDeviceInfo::new_inherited(
                    device_id,
                    kind.convert(),
                    label,
                    group_id,
                ),
            }),
            global,
        )
    }
}

impl InputDeviceInfoMethods<crate::DomTypeHolder> for InputDeviceInfo {}

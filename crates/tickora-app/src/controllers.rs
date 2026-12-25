#[cfg(any(windows, all(target_os = "linux", feature = "controllers")))]
mod reader {
    use gilrs::ev::filter::{Filter, axis_dpad_to_button};
    use gilrs::{Axis as From, Button, EventType, Gilrs, GilrsBuilder};

    use crate::pad::{Axis, Names, PadButton, PadEvent};
    use crate::report::note;

    const SONY: u16 = 0x054c;

    pub struct Controllers(Option<Gilrs>);

    fn names(vendor: Option<u16>, name: &str) -> Names {
        let name = name.to_lowercase();
        let sony = ["playstation", "dualshock", "dualsense", "ps3", "ps4", "ps5"];
        if vendor == Some(SONY) || sony.iter().any(|word| name.contains(word)) {
            Names::PlayStation
        } else {
            Names::Xbox
        }
    }

    fn button(button: Button) -> Option<PadButton> {
        Some(match button {
            Button::South => PadButton::South,
            Button::East => PadButton::East,
            Button::West => PadButton::West,
            Button::North => PadButton::North,
            Button::LeftTrigger => PadButton::LeftShoulder,
            Button::RightTrigger => PadButton::RightShoulder,
            Button::LeftTrigger2 => PadButton::LeftTrigger,
            Button::RightTrigger2 => PadButton::RightTrigger,
            Button::Select => PadButton::Select,
            Button::Start => PadButton::Start,
            Button::LeftThumb => PadButton::LeftStick,
            Button::RightThumb => PadButton::RightStick,
            Button::DPadUp => PadButton::Up,
            Button::DPadDown => PadButton::Down,
            Button::DPadLeft => PadButton::Left,
            Button::DPadRight => PadButton::Right,
            _ => return None,
        })
    }

    fn axis(axis: From) -> Option<Axis> {
        Some(match axis {
            From::LeftStickX => Axis::MoveRight,
            From::LeftStickY => Axis::MoveUp,
            From::RightStickX => Axis::LookRight,
            From::RightStickY => Axis::LookUp,
            _ => return None,
        })
    }

    fn told(event: EventType, names: Names) -> Option<PadEvent> {
        match event {
            EventType::Connected => Some(PadEvent::PluggedIn(names)),
            EventType::Disconnected => Some(PadEvent::Unplugged),
            EventType::ButtonPressed(from, _) => Some(PadEvent::Button(button(from)?, true)),
            EventType::ButtonReleased(from, _) => Some(PadEvent::Button(button(from)?, false)),
            EventType::AxisChanged(from, value, _) => Some(PadEvent::Axis(axis(from)?, value)),
            _ => None,
        }
    }

    impl Controllers {
        pub fn open() -> Controllers {
            match GilrsBuilder::new().with_default_filters(false).build() {
                Ok(gilrs) => Controllers(Some(gilrs)),
                Err(error) => {
                    note(format!("no controllers: {error}"));
                    Controllers(None)
                }
            }
        }

        pub fn poll(&mut self) -> Vec<(usize, PadEvent)> {
            let Some(gilrs) = &mut self.0 else {
                return Vec::new();
            };
            let mut events = Vec::new();
            while let Some(event) = gilrs.next_event().filter_ev(&axis_dpad_to_button, gilrs) {
                gilrs.update(&event);
                let pad = gilrs.gamepad(event.id);
                let names = names(pad.vendor_id(), pad.name());
                if event.event == EventType::Connected {
                    note(format!("controller {} ({names:?})", pad.name()));
                }
                events.extend(told(event.event, names).map(|heard| (event.id.into(), heard)));
            }
            events
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_controller_of_sony_shows_its_own_names_and_every_other_one_those_of_xbox() {
            assert_eq!(names(Some(SONY), "Wireless Controller"), Names::PlayStation);
            assert_eq!(names(None, "PS4 Controller"), Names::PlayStation);
            assert_eq!(names(Some(0x045e), "Xbox Controller"), Names::Xbox);
            assert_eq!(names(None, ""), Names::Xbox);
        }

        #[test]
        fn plugging_in_and_out_is_told_and_unknown_buttons_are_not() {
            let xbox = |event| told(event, Names::Xbox);
            assert_eq!(xbox(EventType::Disconnected), Some(PadEvent::Unplugged));
            let plugged = Some(PadEvent::PluggedIn(Names::Xbox));
            assert_eq!(xbox(EventType::Connected), plugged);
            assert_eq!(xbox(EventType::Dropped), None);
            assert_eq!(button(Button::Unknown), None);
            assert_eq!(axis(From::LeftZ), None);
        }
    }
}

#[cfg(not(any(windows, all(target_os = "linux", feature = "controllers"))))]
mod reader {
    use crate::pad::PadEvent;

    pub struct Controllers;

    impl Controllers {
        pub fn open() -> Controllers {
            Controllers
        }

        pub fn poll(&mut self) -> Vec<(usize, PadEvent)> {
            Vec::new()
        }
    }
}

pub use reader::Controllers;

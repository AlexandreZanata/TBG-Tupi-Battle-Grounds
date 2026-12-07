//! Pointer ownership, first-person sampling and fire-guard checks for `camera_mode::controls`.

use super::*;
#[test]
fn acquiring_or_leaving_a_menu_never_fires() {
    assert_eq!(pointer(false, false, true), Pointer::Acquire);
    assert_eq!(pointer(true, true, true), Pointer::Free);
    assert_eq!(pointer(false, false, false), Pointer::Free);
    assert_eq!(pointer(true, false, true), Pointer::Captured);
}

#[test]
fn closing_the_last_interface_gives_the_pointer_back_but_alt_tab_and_esc_do_not() {
    let play = Moment {
        captured: true,
        focused: true,
        playing: true,
        ..default()
    };
    // G near a counter: the pointer yields on the press and is owed back.
    let owed = resume(
        false,
        Moment {
            opening: true,
            ..play
        },
    );
    assert!(owed);
    // While the counter is open the pointer is free but still owed, even across Alt+Tab.
    let open = Moment {
        captured: false,
        panel: true,
        ..play
    };
    assert!(resume(owed, open));
    assert!(resume(
        owed,
        Moment {
            focused: false,
            ..open
        }
    ));
    // Once nothing is open, it comes back.
    let closed = Moment {
        captured: false,
        ..play
    };
    assert!(resume(owed, closed));
    assert_eq!(
        pointer(false, false, resume(owed, closed)),
        Pointer::Acquire
    );
    // Never while another interface is still open.
    assert_eq!(pointer(false, true, resume(owed, open)), Pointer::Free);
    // Esc with nothing open frees it on purpose; Alt+Tab during play wants a click back.
    assert!(!resume(
        false,
        Moment {
            release: true,
            ..play
        }
    ));
    assert!(!resume(
        true,
        Moment {
            focused: false,
            ..closed
        }
    ));
    // A menu opened with the pointer already free leaves it free.
    assert!(!resume(false, open));
    // Leaving first person drops the claim.
    assert!(!resume(
        true,
        Moment {
            playing: false,
            ..closed
        }
    ));
}

#[test]
fn first_person_pointer_capture_survives_portal_transit_and_restores_on_arrival() {
    let transit_start = Moment {
        captured: true,
        focused: true,
        playing: true,
        transit: true,
        ..default()
    };
    let owed = resume(false, transit_start);
    assert!(owed, "crossing in first person preserves the pointer claim");
    let mid_swap = Moment {
        captured: false,
        focused: true,
        playing: true,
        transit: true,
        ..default()
    };
    assert!(resume(owed, mid_swap));
    let arrived = Moment {
        captured: false,
        focused: true,
        playing: true,
        transit: false,
        ..default()
    };
    assert_eq!(
        pointer(false, false, resume(owed, arrived)),
        Pointer::Acquire,
        "mouse capture restores cleanly once materialization completes"
    );
}

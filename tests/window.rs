use nsh_widgets::{close_window, open_window};

#[test]
fn a_bad_kind_is_refused_before_anything_starts() {
    assert_eq!(open_window("1x").unwrap_err().code(), "invalid_kind");
    assert_eq!(close_window("").unwrap_err().code(), "invalid_kind");
}

#[cfg(not(windows))]
#[test]
fn only_windows_has_a_widget_window() {
    assert_eq!(open_window("Counter").unwrap_err().code(), "unsupported");
    assert_eq!(close_window("Counter").unwrap_err().code(), "unsupported");
}

#[cfg(windows)]
#[test]
fn without_the_helper_it_says_so() {
    if std::env::var_os("NSH_WIDGETS_HOST").is_some() {
        return;
    }
    nsh_widgets::configure("group.dev.supernsh.widgets.tests");
    assert_eq!(open_window("Counter").unwrap_err().code(), "no_widget_host");
}

#[cfg(windows)]
#[test]
#[ignore = "needs NSH_WIDGETS_HOST and NSH_WIDGETS_DIR"]
fn the_helper_opens_and_closes_the_window() {
    std::env::var("NSH_WIDGETS_HOST").unwrap();
    std::env::var("NSH_WIDGETS_DIR").unwrap();
    open_window("Dashboard").unwrap();
    open_window("Dashboard").unwrap();
    close_window("Dashboard").unwrap();
    close_window("Dashboard").unwrap();
}

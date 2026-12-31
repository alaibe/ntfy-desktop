//! The Lucide icons (ISC) the panel uses, on their 24 grid.

use rune::Icon;

macro_rules! lucide {
    ($name:ident, $id:literal, $path:literal) => {
        pub static $name: Icon = Icon {
            name: concat!("lucide-", $id),
            view: 24.0,
            body: concat!(
                r#"<path fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" d=""#,
                $path,
                r#""/>"#
            ),
        };
    };
}

lucide!(ARROW_LEFT, "arrow-left", "m12 19-7-7 7-7M19 12H5");
lucide!(
    BELL_OFF,
    "bell-off",
    "M10.268 21a2 2 0 0 0 3.464 0M17 17H4a1 1 0 0 1-.74-1.673C4.59 13.956 6 12.499 6 8a6 6 0 0 1 .258-1.742M2 2l20 20M8.668 3.01A6 6 0 0 1 18 8c0 2.687.77 4.653 1.707 6.05"
);
lucide!(CHECK_CHECK, "check-check", "M18 6 7 17l-5-5M22 10l-7.5 7.5L13 16");
lucide!(PLUS, "plus", "M12 5v14M5 12h14");
lucide!(
    SLIDERS,
    "sliders-horizontal",
    "M10 5H3M12 19H3M14 3v4M16 17v4M21 12h-9M21 19h-5M21 5h-7M8 10v4M8 12H3"
);
lucide!(
    TRASH,
    "trash",
    "M10 11v6M14 11v6M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M3 6h18M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"
);
lucide!(
    VOLUME_X,
    "volume-x",
    "M11 4.702a.7.7 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.7.7 0 0 0 11 19.298zM16.5 14.5l5-5M16.5 9.5l5 5"
);
lucide!(X, "x", "M18 6 6 18M6 6l12 12");

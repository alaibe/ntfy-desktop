//! ntfy shows tags that match an emoji short code as emoji in front of the title. This is the commonly used part of
//! its table, taken from ntfy-macos (MIT, see THIRD_PARTY_NOTICES.md).

/// Tags that mark a failure. They make a message an alert even at normal priority.
pub fn is_alert_tag(tag: &str) -> bool {
    matches!(
        tag,
        "x" | "rotating_light" | "no_entry" | "sos" | "skull" | "fire" | "stop_sign"
    )
}

pub fn from_tag(tag: &str) -> Option<&'static str> {
    TABLE
        .binary_search_by_key(&tag, |(name, _)| name)
        .ok()
        .map(|i| TABLE[i].1)
}

/// Sorted by name.
#[rustfmt::skip]
const TABLE: &[(&str, &str)] = &[
    ("+1", "👍"), ("-1", "👎"), ("airplane", "✈️"), ("alarm_clock", "⏰"), ("arrow_down", "⬇️"),
    ("arrow_up", "⬆️"), ("arrows_counterclockwise", "🔄"), ("ballot_box_with_check", "☑️"), ("bangbang", "‼️"),
    ("bar_chart", "📊"), ("battery", "🔋"), ("beer", "🍺"), ("bell", "🔔"), ("birthday", "🎂"),
    ("black_circle", "⚫"), ("boom", "💥"), ("broken_heart", "💔"), ("bug", "🐛"), ("bulb", "💡"),
    ("calendar", "📅"), ("camera", "📷"), ("car", "🚗"), ("cat", "🐱"), ("cd", "💿"),
    ("chart_with_downwards_trend", "📉"), ("chart_with_upwards_trend", "📈"), ("checkered_flag", "🏁"),
    ("clap", "👏"), ("clipboard", "📋"), ("cloud", "☁️"), ("coffee", "☕"), ("computer", "💻"),
    ("confetti_ball", "🎊"), ("construction", "🚧"), ("credit_card", "💳"), ("cry", "😢"), ("date", "📅"),
    ("desktop_computer", "🖥️"), ("dog", "🐶"), ("dollar", "💵"), ("door", "🚪"), ("droplet", "💧"), ("dvd", "📀"),
    ("electric_plug", "🔌"), ("email", "📧"), ("envelope", "✉️"), ("exclamation", "❗"), ("eyes", "👀"),
    ("fire", "🔥"), ("floppy_disk", "💾"), ("gear", "⚙️"), ("ghost", "👻"), ("gift", "🎁"),
    ("globe_with_meridians", "🌐"), ("green_circle", "🟢"), ("grinning", "😀"), ("hammer", "🔨"),
    ("hammer_and_wrench", "🛠️"), ("headphones", "🎧"), ("heart", "❤️"), ("heavy_check_mark", "✔️"),
    ("hourglass", "⌛"), ("house", "🏠"), ("house_with_garden", "🏡"), ("inbox_tray", "📥"),
    ("incoming_envelope", "📨"), ("information_source", "ℹ️"), ("iphone", "📱"), ("joy", "😂"), ("key", "🔑"),
    ("keyboard", "⌨️"), ("large_blue_circle", "🔵"), ("link", "🔗"), ("lock", "🔒"), ("loudspeaker", "📢"),
    ("mag", "🔍"), ("mailbox", "📫"), ("medal", "🏅"), ("mega", "📣"), ("memo", "📝"), ("moneybag", "💰"),
    ("muscle", "💪"), ("musical_note", "🎵"), ("negative_squared_cross_mark", "❎"), ("new", "🆕"),
    ("no_bell", "🔕"), ("no_entry", "⛔"), ("no_entry_sign", "🚫"), ("octopus", "🐙"), ("ok", "🆗"),
    ("orange_circle", "🟠"), ("outbox_tray", "📤"), ("package", "📦"), ("page_facing_up", "📄"),
    ("partying_face", "🥳"), ("pencil2", "✏️"), ("penguin", "🐧"), ("phone", "☎️"), ("pizza", "🍕"),
    ("poop", "💩"), ("pray", "🙏"), ("purple_circle", "🟣"), ("pushpin", "📌"), ("question", "❓"), ("rage", "😡"),
    ("recycle", "♻️"), ("red_circle", "🔴"), ("robot", "🤖"), ("rocket", "🚀"), ("rotating_light", "🚨"),
    ("satellite", "📡"), ("scream", "😱"), ("shield", "🛡️"), ("shopping_cart", "🛒"), ("skull", "💀"),
    ("sleeping", "😴"), ("slightly_smiling_face", "🙂"), ("smile", "😄"), ("snowflake", "❄️"), ("sos", "🆘"),
    ("sparkles", "✨"), ("star", "⭐"), ("stop_sign", "🛑"), ("stopwatch", "⏱️"), ("sunny", "☀️"), ("tada", "🎉"),
    ("thermometer", "🌡️"), ("thinking", "🤔"), ("thumbsdown", "👎"), ("thumbsup", "👍"), ("timer_clock", "⏲️"),
    ("triangular_flag_on_post", "🚩"), ("trophy", "🏆"), ("truck", "🚚"), ("umbrella", "☂️"), ("unlock", "🔓"),
    ("video_camera", "📹"), ("warning", "⚠️"), ("wave", "👋"), ("whale", "🐳"), ("white_check_mark", "✅"),
    ("white_circle", "⚪"), ("wrench", "🔧"), ("x", "❌"), ("yellow_circle", "🟡"), ("zap", "⚡"), ("zzz", "💤"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_sorted() {
        assert!(TABLE.is_sorted_by(|a, b| a.0 < b.0));
        assert_eq!(from_tag("rocket"), Some("🚀"));
        assert_eq!(from_tag("api"), None);
    }
}

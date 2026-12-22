//! GTK4 CSS generation from `NbdTheme`.
//!
//! GTK's CSS engine has no custom properties (`var()`), so the stylesheet is
//! generated from the typed token structs at theme load time. This keeps a
//! single source of truth for every color, size, and duration.

use crate::color::Rgb;
use crate::motion::MotionStep;
use crate::theme::NbdTheme;
use crate::typography::{numeric_variant, FontRole, TypeRole};

fn rgba(c: Rgb, alpha: f32) -> String {
    format!("rgba({}, {}, {}, {:.2})", c.r, c.g, c.b, alpha)
}

/// Generates the complete stylesheet for a theme.
pub fn generate(theme: &NbdTheme) -> String {
    let c = &theme.colors;
    let t = &theme.typography;
    let s = &theme.spacing;
    let r = &theme.radii;
    let b = &theme.border;
    let o = &theme.opacity;
    let e = &theme.elevation;
    let m = &theme.motion;

    let fast = m.ms(MotionStep::Fast);
    let normal = m.ms(MotionStep::Normal);
    let slow = m.ms(MotionStep::Slow);
    let transition = if m.reduced {
        String::new()
    } else {
        format!(
            "transition: background-color {fast}ms ease-out, border-color {fast}ms ease-out, color {fast}ms ease-out, opacity {fast}ms ease-out;"
        )
    };
    let panel_transition = if m.reduced {
        String::new()
    } else {
        format!("transition: opacity {normal}ms ease-out, transform {normal}ms ease-out;")
    };
    let overlay_transition = if m.reduced {
        String::new()
    } else {
        format!("transition: opacity {slow}ms ease-out;")
    };

    let shadow = if e.shadow_opacity > 0.0 {
        format!(
            "box-shadow: 0 {}px {}px {};",
            e.shadow_y,
            e.shadow_blur,
            rgba(c.background, e.shadow_opacity)
        )
    } else {
        String::new()
    };

    let font_ui = FontRole::Ui.family();
    let font_display = FontRole::Display.family();
    let font_mono = FontRole::Mono.family();
    let body = t.scaled(TypeRole::Body);
    let body_sm = t.scaled(TypeRole::BodySm);
    let caption = t.scaled(TypeRole::Caption);
    let title = t.scaled(TypeRole::Title);
    let heading_md = t.scaled(TypeRole::HeadingMd);
    let numeric = numeric_variant(t.tabular_numerals);

    format!(
        r#"
/* Generated from NbdTheme ({mode}); do not edit by hand. */
window, .nbd-window {{
    background: {bg};
    color: {fg};
    font-family: {font_ui};
    font-size: {body}px;
}}

.nbd-surface {{
    background: {surface};
    color: {fg};
}}

.nbd-panel {{
    background: {surface};
    color: {fg};
    border-bottom: {bw}px solid {border};
    padding: {s2}px {s5}px;
    min-height: {panel_h}px;
}}

.nbd-panel-text {{
    font-family: {font_mono};
    font-size: {caption}px;
    color: {fg_muted};
    font-variant-numeric: {numeric};
}}

.nbd-panel-context {{
    font-family: {font_ui};
    font-size: {body_sm}px;
    color: {fg};
}}

.nbd-accent-dot {{
    background: {accent};
    color: {accent};
    border-radius: {pill}px;
    min-width: {dot}px;
    min-height: {dot}px;
}}

.nbd-status-dot {{
    background: {fg_subtle};
    color: {fg_subtle};
    border-radius: {pill}px;
    min-width: {dot}px;
    min-height: {dot}px;
}}

.nbd-card {{
    background: {surface};
    color: {fg};
    border: {bw}px solid {border};
    border-radius: {r_lg}px;
    padding: {s5}px;
    {shadow}
}}

.nbd-divider {{
    background: {border};
    color: {border};
    min-height: {bw}px;
    min-width: {bw}px;
}}

.text-title {{
    font-family: {font_display};
    font-size: {title}px;
    color: {fg};
}}

.text-heading {{
    font-family: {font_display};
    font-size: {heading_md}px;
    color: {fg};
}}

.text-body {{
    font-family: {font_ui};
    font-size: {body}px;
    color: {fg};
}}

.text-muted {{
    font-family: {font_ui};
    font-size: {body_sm}px;
    color: {fg_muted};
}}

.text-subtle {{
    font-family: {font_mono};
    font-size: {caption}px;
    color: {fg_subtle};
}}

.nbd-button {{
    background: {surface_raised};
    color: {fg};
    border: {bw}px solid {border};
    border-radius: {r_md}px;
    padding: {s2}px {s4}px;
    font-family: {font_ui};
    font-size: {body}px;
    {transition}
    outline: none;
}}

.nbd-button:hover {{
    background: {surface_hover};
}}

.nbd-button:active {{
    background: {surface};
    border-color: {fg_muted};
}}

.nbd-button:focus-visible {{
    border: {fw}px solid {fg};
    box-shadow: 0 0 0 {fo}px {bg};
}}

.nbd-button:disabled {{
    opacity: {disabled};
    color: {fg_muted};
}}

.nbd-button:disabled:hover {{
    background: {surface_raised};
    border-color: {border};
}}

.nbd-button-primary {{
    background: {fg};
    color: {bg};
    border-color: {fg};
}}

.nbd-button-primary:hover {{
    background: {hover_fg};
    border-color: {hover_fg};
    color: {bg};
}}

.nbd-button-primary:active {{
    background: {active_fg};
    border-color: {active_fg};
    color: {bg};
}}

.nbd-icon-button {{
    background: transparent;
    color: {fg};
    border: {bw}px solid transparent;
    border-radius: {r_sm}px;
    padding: {s2}px;
    {transition}
    outline: none;
}}

.nbd-icon-button:hover {{
    background: {surface_hover};
    border-color: {border};
}}

.nbd-icon-button:active {{
    background: {surface_raised};
}}

.nbd-icon-button:focus-visible {{
    border: {fw}px solid {fg};
    box-shadow: 0 0 0 {fo}px {surface};
}}

.nbd-icon-button:disabled {{
    opacity: {disabled};
}}

.nbd-clock-caption {{
    font-family: {font_mono};
    font-size: {caption}px;
    color: {fg_muted};
    letter-spacing: 2px;
}}

.nbd-clock-date {{
    font-family: {font_mono};
    font-size: {body_sm}px;
    color: {fg_muted};
    font-variant-numeric: {numeric};
}}

.nbd-dock {{
    background: {surface};
    color: {fg};
    border: {bw}px solid {border};
    border-radius: {r_xl}px;
    padding: {s2}px;
    {shadow}
}}

.nbd-dock-item {{
    background: transparent;
    color: {fg};
    border: {bw}px solid transparent;
    border-radius: {r_md}px;
    padding: {s2}px;
    {transition}
    outline: none;
}}

.nbd-dock-item:hover {{
    background: {surface_hover};
    border-color: {border};
}}

.nbd-dock-item:active {{
    background: {surface};
}}

.nbd-dock-item:focus-visible {{
    border: {fw}px solid {fg};
    box-shadow: 0 0 0 {fo}px {surface};
}}

.nbd-dock-item-active {{
    background: {surface_raised};
    border-color: {border};
}}

.nbd-dock-running-dot {{
    background: {fg_muted};
    color: {fg_muted};
    border-radius: {pill}px;
    min-width: {s1}px;
    min-height: {s1}px;
}}

.nbd-dock-active-bar {{
    background: {accent};
    color: {accent};
    border-radius: {pill}px;
    min-width: {s1}px;
    min-height: {s1}px;
}}

.nbd-backdrop {{
    background: {backdrop};
    {overlay_transition}
}}

.nbd-fade-out {{
    opacity: 0;
}}

.nbd-launcher {{
    background: {surface};
    color: {fg};
    border: {bw}px solid {border};
    border-radius: {r_xl}px;
    padding: {s6}px;
    min-width: {launcher_min}px;
    {shadow}
    {panel_transition}
}}

.nbd-launcher-entry {{
    background: {bg};
    color: {fg};
    border: {bw}px solid {border};
    border-radius: {r_md}px;
    padding: {s3}px {s4}px;
    font-family: {font_ui};
    font-size: {title}px;
    outline: none;
    box-shadow: none;
    {transition}
}}

.nbd-launcher-entry:focus,
.nbd-launcher-entry:focus-within {{
    border-color: {fg};
    outline: none;
    box-shadow: none;
}}

.nbd-launcher-list {{
    background: transparent;
}}

.nbd-launcher-row {{
    background: transparent;
    color: {fg};
    border: {bw}px solid transparent;
    border-radius: {r_md}px;
    padding: {s3}px {s4}px;
    outline: none;
    box-shadow: none;
    {transition}
}}

.nbd-launcher-row:hover {{
    background: {surface_hover};
}}

.nbd-launcher-row:selected,
.nbd-launcher-row:selected:focus {{
    background: {surface_raised};
    border-color: {border};
    outline: none;
    box-shadow: none;
}}

.nbd-launcher-row-title {{
    font-family: {font_ui};
    font-size: {body}px;
    color: {fg};
}}

.nbd-launcher-row-subtitle {{
    font-family: {font_mono};
    font-size: {caption}px;
    color: {fg_subtle};
}}

.nbd-launcher-empty {{
    font-family: {font_mono};
    font-size: {body_sm}px;
    color: {fg_muted};
    padding: {s6}px {s4}px;
}}

.nbd-menu {{
    background: {surface_raised};
    color: {fg};
    border: {bw}px solid {border};
    border-radius: {r_lg}px;
    padding: {s2}px;
    {shadow}
}}

.nbd-menu-item {{
    background: transparent;
    color: {fg};
    border: {bw}px solid transparent;
    border-radius: {r_sm}px;
    padding: {s2}px {s3}px;
    font-family: {font_ui};
    font-size: {body_sm}px;
    {transition}
    outline: none;
}}

.nbd-menu-item:hover {{
    background: {surface_hover};
    border-color: {border};
}}

.nbd-menu-item:focus-visible {{
    border: {fw}px solid {fg};
}}

.nbd-menu-item:checked {{
    background: {surface_hover};
    color: {fg};
    border-color: {accent};
}}

.nbd-button:focus,
.nbd-icon-button:focus,
.nbd-menu-item:focus,
.nbd-qs-tile:focus,
.nbd-dock-item:focus {{
    outline: none;
    box-shadow: none;
    border-color: {fg};
}}

.nbd-icon-button:checked {{
    background: {surface_hover};
    border-color: {fg};
    color: {fg};
}}

.nbd-cc {{
    padding: {s4}px;
}}

.nbd-popover > contents {{
    background: {surface};
    color: {fg};
    border: {bw}px solid {border};
    border-radius: {r_xl}px;
    padding: 0;
}}

.nbd-popover > arrow {{
    background: {surface};
    border: {bw}px solid {border};
}}

.nbd-cc-title {{
    font-family: {font_mono};
    font-size: {caption}px;
    color: {fg_muted};
    letter-spacing: 2px;
}}

.nbd-cc-meta {{
    font-family: {font_mono};
    font-size: {caption}px;
    color: {fg_subtle};
    font-variant-numeric: {numeric};
}}

.nbd-qs-tile {{
    background: {surface_raised};
    color: {fg};
    border: {bw}px solid {border};
    border-radius: {r_md}px;
    padding: {s2}px {s3}px;
    {transition}
    outline: none;
}}

.nbd-qs-tile:hover {{
    background: {surface_hover};
}}

.nbd-qs-tile:active {{
    background: {surface};
}}

.nbd-qs-tile:focus-visible {{
    border: {fw}px solid {fg};
}}

.nbd-qs-tile-active {{
    background: {fg};
    border-color: {fg};
}}

.nbd-qs-tile-active:hover {{
    background: {hover_fg};
    border-color: {hover_fg};
}}

.nbd-qs-title {{
    font-family: {font_ui};
    font-size: {body_sm}px;
    color: {fg};
}}

.nbd-qs-state {{
    font-family: {font_mono};
    font-size: {caption}px;
    color: {fg_subtle};
    font-variant-numeric: {numeric};
}}

.nbd-qs-tile-active .nbd-qs-title,
.nbd-qs-tile-active .nbd-qs-state {{
    color: {bg};
}}

.nbd-scale trough,
.nbd-scale:hover trough,
.nbd-scale:focus trough,
.nbd-scale:focus-within trough {{
    background: {border};
    background-image: none;
    border: none;
    box-shadow: none;
    border-radius: {pill}px;
    min-height: 4px;
}}

.nbd-scale trough highlight,
.nbd-scale:hover trough highlight,
.nbd-scale:focus trough highlight,
.nbd-scale:focus-within trough highlight {{
    background: {fg};
    background-image: none;
    border: none;
    box-shadow: none;
    margin: 0;
    border-radius: {pill}px;
}}

.nbd-scale slider,
.nbd-scale:hover slider,
.nbd-scale:focus slider,
.nbd-scale:focus-within slider {{
    background: {fg};
    background-image: none;
    border: none;
    box-shadow: none;
    margin-top: 0;
    margin-bottom: 0;
    margin-left: 0;
    margin-right: 0;
    border-radius: {pill}px;
    min-width: 16px;
    min-height: 16px;
}}

.nbd-scale {{
    outline: none;
}}

.nbd-scale:focus-visible slider {{
    box-shadow: 0 0 0 2px {bg}, 0 0 0 4px {fg};
}}

.nbd-menu-item check {{
    background: {surface_raised};
    background-image: none;
    border: {bw}px solid {border};
    border-radius: 3px;
    color: {bg};
    min-width: 12px;
    min-height: 12px;
}}

.nbd-menu-item:checked check {{
    background: {fg};
    border-color: {fg};
    color: {bg};
}}

.nbd-meter trough {{
    background: {border};
    border-radius: {pill}px;
    min-height: 4px;
}}

.nbd-meter progress {{
    background: {fg_muted};
    border-radius: {pill}px;
}}

.nbd-notification {{
    background: {surface_raised};
    color: {fg};
    border: {bw}px solid {border};
    border-radius: {r_lg}px;
    padding: {s3}px {s4}px;
    {shadow}
}}

.nbd-notification-critical {{
    border-left: 2px solid {accent};
}}

.nbd-notification-app {{
    font-family: {font_mono};
    font-size: {caption}px;
    color: {fg_muted};
}}

.nbd-notification-critical-tag {{
    font-family: {font_mono};
    font-size: {caption}px;
    color: {accent};
}}

.nbd-notification-title {{
    font-family: {font_ui};
    font-size: {body}px;
    color: {fg};
}}

.nbd-notification-body {{
    font-family: {font_ui};
    font-size: {body_sm}px;
    color: {fg_muted};
}}

.nbd-notification-action {{
    background: {surface};
    color: {fg};
    border: {bw}px solid {border};
    border-radius: {r_sm}px;
    padding: 2px {s2}px;
    font-family: {font_ui};
    font-size: {caption}px;
    {transition}
}}

.nbd-notification-action:hover {{
    background: {surface_hover};
}}

.nbd-notification-close {{
    padding: 0 2px;
}}

.nbd-badge {{
    background: {fg};
    color: {bg};
    border-radius: {pill}px;
    font-family: {font_mono};
    font-size: {caption}px;
    font-variant-numeric: {numeric};
    min-width: 12px;
    min-height: 12px;
    padding: 1px 4px;
}}

.nbd-toasts {{
    margin-top: {s12}px;
    margin-right: {s4}px;
}}
"#,
        mode = theme.mode.as_str(),
        bg = c.background.to_hex(),
        surface = c.surface.to_hex(),
        surface_raised = c.surface_raised.to_hex(),
        surface_hover = c.surface_hover.to_hex(),
        fg = c.foreground.to_hex(),
        fg_muted = c.foreground_muted.to_hex(),
        fg_subtle = c.foreground_subtle.to_hex(),
        border = c.border.to_hex(),
        accent = c.accent.to_hex(),
        backdrop = rgba(c.background, o.backdrop),
        disabled = o.disabled,
        hover_fg = c.foreground.mix(c.background, 0.14).to_hex(),
        active_fg = c.foreground.mix(c.background, 0.26).to_hex(),
        bw = b.width,
        fw = b.focus_width,
        fo = b.focus_offset,
        r_md = r.md,
        r_lg = r.lg,
        r_xl = r.xl,
        r_sm = r.sm,
        pill = r.pill,
        s1 = s.s1,
        s2 = s.s2,
        s3 = s.s3,
        s4 = s.s4,
        s5 = s.s5,
        s6 = s.s6,
        s12 = s.s12,
        dot = s.s1 + 2,
        panel_h = s.s10,
        launcher_min = s.s16 * 8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeMode;

    #[test]
    fn uses_theme_tokens() {
        let dark = generate(&NbdTheme::new(ThemeMode::Dark));
        assert!(dark.contains("#080808"));
        assert!(dark.contains("#E62828"));
        assert!(dark.contains("border-radius: 14px"));
        assert!(dark.contains("transition: background-color 120ms"));

        let light = generate(&NbdTheme::new(ThemeMode::Light));
        assert!(light.contains("#F2F2F2"));
        assert!(light.contains("#FFFFFF"));
    }

    #[test]
    fn reduced_motion_removes_transitions() {
        let css = generate(&NbdTheme::new(ThemeMode::Dark).with_reduced_motion(true));
        assert!(!css.contains("transition:"));
    }
}

# NBD Design System

**Project:** Nothing, but Desktop (NBD)\
**Document:** `DESIGN.md`\
**Version:** 0.1.0\
**Status:** Design baseline\
**Target:** Native Linux Wayland Desktop Environment

------------------------------------------------------------------------

## 1. Purpose

This document defines the visual language, interaction principles,
component rules, motion behavior, and accessibility requirements for
Nothing, but Desktop (NBD).

NBD is an independent Linux desktop environment inspired by the visual
language of Nothing OS. It is not an official Nothing product and must
not imply affiliation with Nothing Technology Limited.

The design goal is to create a desktop that feels precise, calm,
technical, tactile, and recognizably Nothing-inspired while remaining
practical for everyday desktop use.

This document is normative for NBD-owned UI components. Where a
requirement uses **MUST**, **SHOULD**, or **MAY**, interpret those terms
as follows:

-   **MUST**: required for conformance.
-   **SHOULD**: recommended unless there is a documented reason not to
    follow it.
-   **MAY**: optional.

## 2. Design principles

### 2.1 Monochrome first

The interface MUST be predominantly monochrome. Black, white, and
neutral greys form the foundation. Accent colors are reserved for
meaningful states and focused attention.

### 2.2 Information over decoration

Every visible element SHOULD communicate information or provide an
action. Decorative details MUST NOT reduce legibility or compete with
content.

### 2.3 Distinctive typography

Typography is a primary part of the NBD identity. Large numerals,
compact labels, clear hierarchy, and restrained monospaced details
SHOULD be used consistently.

### 2.4 Geometric clarity

Surfaces, dividers, icons, and controls SHOULD use simple geometry,
consistent alignment, and predictable spacing.

### 2.5 Tactile interaction

Controls SHOULD provide clear feedback through state changes, subtle
motion, and contrast. Interactions MUST remain understandable without
animation.

### 2.6 Desktop practicality

The design MUST prioritize window management, keyboard navigation,
application compatibility, readable text, and efficient use of screen
space. A faithful visual direction must not come at the expense of
usability.

## 3. Visual identity

### 3.1 Core palette

The initial dark theme uses the following design tokens:

  Token                             Value Intended use
  --------------------------- ----------- ------------------------------
  `color.background`            `#080808` Main desktop background
  `color.surface`               `#151515` Panels and cards
  `color.surface-raised`        `#202020` Menus and elevated surfaces
  `color.surface-hover`         `#2A2A2A` Hovered surfaces
  `color.foreground`            `#F4F4F4` Primary text and icons
  `color.foreground-muted`      `#A3A3A3` Secondary text
  `color.foreground-subtle`     `#737373` Metadata and inactive labels
  `color.border`                `#383838` Dividers and outlines
  `color.accent`                `#E62828` Primary accent
  `color.success`               `#78A88A` Success state
  `color.warning`               `#D6A34A` Warning state
  `color.error`                 `#E05252` Error state

The accent red MUST be used sparingly. It MAY identify the active
selection, a critical notification, recording state, or a deliberate
brand detail. It MUST NOT be applied to every interactive element.

Semantic state colors MUST remain distinguishable from the brand accent.

### 3.2 Light theme

NBD SHOULD support a light theme. The light theme MUST preserve the same
hierarchy and token semantics rather than simply inverting every pixel.

Suggested initial values:

  Token                             Value
  --------------------------- -----------
  `color.background`            `#F2F2F2`
  `color.surface`               `#FFFFFF`
  `color.surface-raised`        `#E8E8E8`
  `color.surface-hover`         `#DEDEDE`
  `color.foreground`            `#101010`
  `color.foreground-muted`      `#555555`
  `color.foreground-subtle`     `#777777`
  `color.border`                `#D0D0D0`
  `color.accent`                `#D92323`

All text and icon combinations MUST be checked for adequate contrast.

### 3.3 Color usage rules

-   The desktop background SHOULD be dark and visually quiet by default.
-   Large surfaces SHOULD use neutral colors, not accent red.
-   Borders SHOULD be subtle but visible where they communicate grouping
    or boundaries.
-   Disabled controls MUST remain legible.
-   Status MUST never be communicated by color alone; pair color with
    text, icon shape, or another clear signal.

## 4. Typography

### 4.1 Font roles

NBD SHOULD use separate font roles:

  -----------------------------------------------------------------------
  Role                    Font direction          Usage
  ----------------------- ----------------------- -----------------------
  UI                      Neutral sans-serif      Menus, labels,
                                                  controls, body text

  Display                 Geometric or            Large headings and
                          distinctive sans-serif  clock

  Mono                    Monospaced              System metrics,
                                                  technical values,
                                                  timestamps

  Dot display             Licensed dot-matrix     Decorative headings and
                          typeface or generated   selected numeric
                          pattern                 displays
  -----------------------------------------------------------------------

Candidate UI fonts include Inter or another high-quality open font with
broad language coverage. Candidate mono fonts include IBM Plex Mono or
another readable open monospaced family.

The project MUST verify font licenses before bundling assets. The system
MUST provide a fallback font chain.

### 4.2 Typography scale

Initial scale, expressed in logical pixels:

  Token                 Size Typical use
  ------------------- ------ ----------------------------
  `type.display-xl`       64 Hero clock / large display
  `type.display-lg`       48 Large headings
  `type.heading-lg`       32 Panel headings
  `type.heading-md`       24 Section headings
  `type.title`            18 Card and window titles
  `type.body`             14 Standard interface text
  `type.body-sm`          12 Secondary text
  `type.caption`          10 Compact metadata

These are starting values, not rigid physical sizes. Components MUST
account for output scale and user text scaling.

### 4.3 Typography rules

-   Use sentence case for ordinary labels.
-   Use uppercase sparingly for compact technical labels and section
    markers.
-   Avoid long passages in all caps.
-   Use tabular numerals for clocks, counters, and aligned system
    metrics.
-   Do not use dot-matrix typography for long body text.
-   Text MUST remain readable at common fractional display scales.

## 5. Geometry and spacing

### 5.1 Spacing scale

Use a base spacing unit of 4 logical pixels.

  Token          Value
  ------------ -------
  `space.1`          4
  `space.2`          8
  `space.3`         12
  `space.4`         16
  `space.5`         20
  `space.6`         24
  `space.8`         32
  `space.10`        40
  `space.12`        48
  `space.16`        64

Components SHOULD use this scale rather than arbitrary spacing values.

### 5.2 Corner radius

  Token             Value Usage
  --------------- ------- ----------------------------------------
  `radius.none`         0 Sharp separators and selected geometry
  `radius.sm`           6 Small controls
  `radius.md`          10 Buttons and compact cards
  `radius.lg`          14 Panels and cards
  `radius.xl`          20 Large overlays
  `radius.pill`       999 Pills and circular controls

Avoid excessive rounding. NBD should feel geometric, not bubbly.

### 5.3 Borders and elevation

-   Prefer thin borders over heavy shadows.
-   Use elevation only to communicate stacking and interaction.
-   Avoid glassmorphism as a default visual treatment.
-   Avoid unnecessary gradients.
-   Focus indicators MUST be visible against both dark and light
    surfaces.

## 6. Iconography and dot language

### 6.1 Icons

Icons SHOULD be simple, geometric, and consistent in stroke weight. Use
a single icon family where possible.

Icon sizes:

-   16 px: compact inline controls.
-   20 px: standard controls.
-   24 px: primary navigation.
-   32 px: prominent actions or launcher items.

Icons MUST have accessible names when interactive. Do not rely on an
icon alone where the action may be ambiguous.

### 6.2 Dot Matrix

Dot Matrix is a signature visual motif, not a universal texture.

Permitted uses include:

-   Large clock numerals.
-   Section titles and short labels.
-   Selected decorative dividers.
-   Loading or progress indicators.
-   Wallpaper details.
-   Small status visualizations.

Rules:

-   Dot patterns MUST preserve sufficient contrast.
-   Dot Matrix MUST NOT be used for dense body copy.
-   Decorative dot patterns MUST NOT resemble disabled or loading
    states.
-   The system SHOULD support a reduced-decoration setting.

### 6.3 Brand marks

NBD MUST use its own project identity. It MUST NOT reproduce the Nothing
logo or imply official affiliation. Nothing-inspired design references
may be described in documentation, but NBD branding must remain
distinct.

## 7. Shell layout

### 7.1 Desktop

The desktop is the base surface behind application windows.

It SHOULD support:

-   Solid-color and image wallpapers.
-   Optional clock and date widgets.
-   Workspace overview entry point.
-   Desktop-level keyboard shortcuts.
-   Optional desktop widgets in a later release.

The desktop MUST NOT obstruct application interaction or reserve large
areas unnecessarily.

### 7.2 Top panel

The top panel provides compact system and session information.

Potential contents:

-   Workspace indicator.
-   Active application or window context.
-   Network state.
-   Audio state.
-   Battery and power state where applicable.
-   Clock and date.
-   Control Center entry point.

The panel MUST adapt to screen size and output scale. It SHOULD avoid
displaying redundant information already visible in another open panel.

### 7.3 Dock

The Dock provides access to pinned and running applications.

Requirements:

-   Configurable position.
-   Clear distinction between pinned and running applications.
-   Visible active application state.
-   Keyboard navigation.
-   Tooltips for icons without visible labels.
-   Optional auto-hide.
-   Configurable icon size.

Hover enlargement MAY be used, but it MUST be restrained and MUST NOT
cause unstable layout movement.

### 7.4 Launcher

The Launcher is a keyboard-first application and command entry point.

Requirements:

-   Open from a configurable shortcut.
-   Search installed applications.
-   Navigate results with arrow keys.
-   Launch with Enter.
-   Escape closes the Launcher.
-   Search results MUST be accessible without a mouse.
-   Search MUST remain responsive with a large application list.

The Launcher MAY later support files, settings, and system actions.
These extensions must not make application search slower.

### 7.5 Control Center

The Control Center groups frequently used system controls.

Potential controls:

-   Audio output and volume.
-   Network connections.
-   Bluetooth.
-   Display brightness where supported.
-   Power profile.
-   Night light or color temperature where supported.
-   Session actions.

NBD MUST use existing Linux services and APIs rather than implementing
hardware control independently.

### 7.6 Notifications

Notifications SHOULD be compact and non-disruptive.

Requirements:

-   Clear application identity.
-   Distinct title and body hierarchy.
-   Optional action buttons.
-   Dismiss and timeout behavior.
-   Do-not-disturb support in a later release.
-   Correct urgency handling.

Critical notifications MUST remain distinguishable from ordinary
informational notifications.

## 8. Components

The UI toolkit SHOULD expose reusable primitives and composed
components.

### 8.1 Primitive components

-   `Text`
-   `Icon`
-   `Button`
-   `IconButton`
-   `Divider`
-   `Surface`
-   `Card`
-   `Slider`
-   `Toggle`
-   `ProgressIndicator`
-   `Tooltip`
-   `ScrollView`
-   `TextInput`

### 8.2 Composed components

-   `Panel`
-   `Menu`
-   `Popover`
-   `NotificationCard`
-   `ApplicationItem`
-   `DockItem`
-   `MetricCard`
-   `SettingsRow`
-   `QuickSettingTile`
-   `ClockWidget`

### 8.3 Component contract

Every interactive component MUST define:

-   Visual states: normal, hover, pressed, focused, disabled.
-   Keyboard behavior.
-   Pointer behavior.
-   Accessible role and label.
-   Layout constraints.
-   Animation behavior, if any.

Components SHOULD be stateless where practical. State ownership belongs
to the containing feature or application unless the component is
explicitly designed to manage internal state.

## 9. Interaction model

### 9.1 Input

NBD MUST support keyboard and pointer input. Touch and gesture support
MAY be added later.

All primary operations MUST be possible using the keyboard.

### 9.2 Focus

-   Focus MUST be visually apparent.
-   Focus order MUST be predictable.
-   Opening an overlay SHOULD move focus into that overlay.
-   Closing an overlay SHOULD restore focus to the originating control
    where possible.
-   Focus MUST NOT be indicated by color alone.

### 9.3 Feedback

Every user action SHOULD receive timely feedback. Examples include:

-   Button pressed state.
-   Toggle state change.
-   Slider value update.
-   Window focus border.
-   Launcher result selection.
-   Notification dismissal.

Avoid sounds for routine interactions by default. Audio feedback MAY be
configurable.

## 10. Motion and animation

Motion should make the interface feel responsive and coherent, not slow
or theatrical.

### 10.1 Timing tokens

  Token                 Duration Usage
  ------------------- ---------- -------------------------------
  `motion.instant`         80 ms Immediate feedback
  `motion.fast`           120 ms Hover and small state changes
  `motion.normal`         180 ms Standard transitions
  `motion.slow`           260 ms Larger panel transitions
  `motion.emphasis`       360 ms Selected large transitions

### 10.2 Easing

Use consistent easing curves:

-   Standard: ease-out for entering and direct feedback.
-   Exit: ease-in for dismissals.
-   Spatial: smooth ease-in-out for movement between positions.
-   Avoid overshoot and bounce as default behavior.

### 10.3 Motion rules

-   Animations MUST NOT block input longer than necessary.
-   Important state changes MUST remain understandable when animation is
    disabled.
-   Reduced-motion preference MUST be respected.
-   Window movement and resizing MUST remain responsive.
-   Avoid animating large blurred surfaces or expensive full-screen
    effects without measured performance justification.

### 10.4 Animation budget

The UI SHOULD aim for 60 FPS on supported hardware at the target output
resolution. Frame pacing is more important than decorative complexity.

Performance MUST be profiled on actual hardware. Do not assume that a
GPU renderer automatically guarantees smoothness.

## 11. Accessibility and localization

Accessibility is a core requirement, not a post-release feature.

NBD SHOULD provide:

-   Keyboard-only operation.
-   High-contrast theme.
-   Text scaling.
-   Reduced motion.
-   Clear focus indicators.
-   Meaningful accessible labels and roles.
-   Screen-reader integration through an appropriate accessibility
    bridge.
-   Color-independent status communication.

The interface MUST support UTF-8 and Unicode text. Font fallback MUST
cover the languages supported by the system, including Cyrillic.

Date, time, number, and measurement formatting SHOULD respect system
locale settings.

## 12. Responsive behavior and outputs

NBD is a desktop environment, but it must work across different display
configurations.

The Shell MUST account for:

-   Different resolutions.
-   Fractional scaling.
-   Multiple monitors.
-   Different monitor refresh rates.
-   Hot-plugging and unplugging outputs.
-   Different logical output sizes.

Panels and Dock MUST adapt to available space. Fixed pixel assumptions
MUST NOT be used for all displays.

## 13. Performance and resource constraints

The design system must remain lightweight.

Targets for the initial desktop shell, to be measured rather than
assumed:

-   Avoid unnecessary background polling.
-   Prefer event-driven updates.
-   Avoid continuous redraw when nothing changes.
-   Cache text layouts and reusable assets.
-   Limit expensive shadows, blur, and transparency.
-   Keep animations interruptible.
-   Ensure UI components do not block the compositor event loop.

Performance measurements SHOULD include:

-   Idle CPU usage.
-   Idle memory usage.
-   Frame time and frame pacing.
-   GPU usage.
-   Startup time.
-   Input-to-feedback latency.

NBD 0.1 is a development milestone, not a performance-certified release.

## 14. Design tokens and implementation

Design tokens MUST be centralized and must not be duplicated as
unrelated hard-coded values across components.

Suggested token groups:

``` text
color/
type/
space/
radius/
border/
motion/
opacity/
elevation/
icon/
```

The initial implementation SHOULD expose tokens through a typed Rust
module. Theme values may later be loaded from configuration, with
validation and safe defaults.

Example conceptual API:

``` rust
pub struct NbdTheme {
    pub colors: ColorTokens,
    pub typography: TypographyTokens,
    pub spacing: SpacingTokens,
    pub radii: RadiusTokens,
    pub motion: MotionTokens,
}
```

The concrete API may evolve, but components MUST consume shared tokens.

## 15. Design review checklist

A component is ready for integration when:

-   [ ] It follows the monochrome-first palette.
-   [ ] Accent red is used intentionally.
-   [ ] Typography follows the defined hierarchy.
-   [ ] Spacing and geometry use shared tokens.
-   [ ] Hover, pressed, focused, and disabled states exist.
-   [ ] Keyboard interaction is supported.
-   [ ] Focus is clearly visible.
-   [ ] Text remains readable at supported scales.
-   [ ] Reduced motion is respected.
-   [ ] The component does not redraw unnecessarily.
-   [ ] Accessibility labels and roles are provided where relevant.
-   [ ] It behaves correctly in dark and light themes, where supported.

## 16. NBD 0.1 visual scope

The first release should establish a small, coherent visual foundation
rather than attempt to implement the entire desktop.

NBD 0.1 SHOULD include:

1.  Dark desktop background.
2.  Typography and color tokens.
3.  Basic desktop surface.
4.  Large clock treatment.
5.  Minimal Dock.
6.  Basic Launcher surface.
7.  Reusable buttons, text, cards, and dividers.
8.  Basic hover, focus, and open/close motion.

The Control Center, full notification center, complete widget framework,
and comprehensive settings application are later milestones.

## 17. Non-goals

The design system does not define:

-   A complete Linux distribution.
-   A replacement for system services such as NetworkManager or
    PipeWire.
-   A proprietary application ecosystem.
-   Exact reproduction of Nothing OS assets or source code.
-   A requirement to use blur, transparency, or complex visual effects.
-   A fixed layout that only works at one resolution.

## 18. Final design direction

NBD should feel like a carefully engineered desktop instrument: quiet
when idle, expressive when active, information-dense when needed, and
visually consistent throughout.

Its identity comes from the combination of monochrome surfaces,
distinctive typography, geometric structure, Dot Matrix details, precise
motion, and disciplined use of red.

**The interface should be unmistakably NBD, Nothing-inspired, and
genuinely useful as a Linux desktop.**

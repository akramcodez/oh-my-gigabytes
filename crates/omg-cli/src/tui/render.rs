//! Pure rendering from `AppState`; this module never touches SQLite.
use super::{AppState, Menu, Tab, Tone, theme::*};
use omg_core::{bytes, catalog::Finding, planning::Plan, rollup::Child};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};
use std::{borrow::Cow, sync::atomic::Ordering};

type Lines = Vec<Line<'static>>;

/// Path/name styling: red and underlined when the item is saved in OMG Trash.
fn path_style(base: Style, in_trash: bool, theme: &Theme) -> Style {
    if in_trash {
        theme
            .danger()
            .add_modifier(ratatui::style::Modifier::UNDERLINED)
    } else {
        base
    }
}

/// The last component of a root-relative path. Split on the stored `/` before converting for
/// display: on Windows the display form uses backslashes, so splitting it afterwards showed whole
/// paths.
fn name_of(raw: &[u8]) -> String {
    clean(raw.rsplit(|&b| b == b'/').next().unwrap_or(raw))
}

pub fn visible_findings(state: &AppState) -> Vec<&Finding> {
    let tiers = ["", "review", "info", "protected"];
    state
        .summary
        .as_ref()
        .map(|s| {
            s.findings
                .iter()
                .filter(|f| state.tier == 0 || f.effective_tier == tiers[state.tier])
                .collect()
        })
        .unwrap_or_default()
}
pub fn visible_children(state: &AppState) -> Vec<&Child> {
    state
        .current_dir()
        .map(|d| d.children.iter().collect())
        .unwrap_or_default()
}
pub fn row_count(state: &AppState) -> usize {
    match state.tab {
        Tab::Overview => 0,
        Tab::Browse => visible_children(state).len(),
        Tab::Findings => visible_findings(state).len(),
        Tab::Trash => state.summary.as_ref().map_or(0, |s| s.marked.len()),
        Tab::Deleted => state.summary.as_ref().map_or(0, |s| s.deleted.len()),
    }
}

/// Rows kept between the cursor and the top or bottom edge while scrolling (like yazi's
/// scrolloff). The view stops at the ends of the list, so the cursor still reaches them.
const SCROLLOFF: usize = 5;

/// First row to draw for a list of `len` rows with `visible` rows on screen. Starts from the
/// previous frame's offset and moves only as far as needed to keep the margin around the cursor.
pub fn scroll_start(state: &AppState, len: usize, visible: usize) -> usize {
    let visible = visible.max(1);
    let margin = SCROLLOFF.min(visible.saturating_sub(1) / 2);
    let max_start = len.saturating_sub(visible);
    let cursor = state.cursor.min(len.saturating_sub(1));
    let mut start = state.scroll.get().min(max_start);
    if cursor < start + margin {
        start = cursor.saturating_sub(margin);
    }
    if cursor + margin >= start + visible {
        start = cursor + margin + 1 - visible;
    }
    let start = start.min(max_start);
    state.scroll.set(start);
    start
}

/// Cuts a line to `width` columns, ending it with "…" when something was cut.
fn fit(line: Line<'static>, width: usize) -> Line<'static> {
    if line.width() <= width {
        return line;
    }
    let mut used = 0;
    let mut spans = vec![];
    for span in line.spans {
        let room = width.saturating_sub(used + 1);
        if used + span.width() <= room {
            used += span.width();
            spans.push(span);
            continue;
        }
        let mut text = String::new();
        for c in span.content.chars() {
            let w = Span::raw(c.to_string()).width();
            if used + w > room {
                break;
            }
            used += w;
            text.push(c);
        }
        spans.push(Span::styled(text, span.style));
        spans.push(Span::styled("…", span.style));
        break;
    }
    Line::from(spans)
}

fn tone(theme: &Theme, tone: Tone) -> Style {
    match tone {
        Tone::Normal => Style::new(),
        Tone::Warn => theme.warn(),
        Tone::Danger => theme.danger(),
    }
}

pub fn render(frame: &mut Frame<'_>, state: &AppState, theme: &Theme) {
    let area = frame.area();
    if let Some(base) = theme.base() {
        frame.render_widget(Block::new().style(base), area);
    }
    if area.width < 50 || area.height < 16 {
        frame.render_widget(
            Paragraph::new("OMG! Terminal too small: resize to at least 50×16 (q quits).")
                .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let rows = Layout::vertical([
        Constraint::Length(6),
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
        Constraint::Length(3),
        Constraint::Length(1),
    ])
    .split(area);
    header(frame, rows[0], state, theme);
    tabs(frame, rows[1], state, theme);
    let (width, height) = (rows[2].width as usize, rows[2].height as usize);
    let body: Lines = if state.help {
        help(theme, state.wsl)
    } else if let Some(plan) = &state.plan {
        plan_view(plan, theme)
    } else {
        match state.tab {
            Tab::Overview => overview(state, theme, width),
            Tab::Browse => browse(state, theme, width, height),
            Tab::Findings => findings(state, theme, width, height),
            Tab::Trash => trash(state, theme, width, height),
            Tab::Deleted => deleted(state, theme, width, height),
        }
    };
    frame.render_widget(Paragraph::new(body).wrap(Wrap { trim: false }), rows[2]);
    frame.render_widget(
        Paragraph::new(fit(status_line(state, theme), usize::from(area.width))),
        rows[3],
    );
    options_bar(frame, rows[4], state, theme);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "  m options · ? shortcuts · 1-5 views · q quit",
            theme.dim(),
        ))),
        rows[5],
    );
    if let Some(menu) = &state.menu {
        menu_overlay(frame, area, menu, theme);
    }
}

fn header(frame: &mut Frame<'_>, area: Rect, state: &AppState, theme: &Theme) {
    let inner = area.width.saturating_sub(4) as usize;
    let rows = banner(inner.saturating_sub(24).max(13));
    let brand_row = |row: &str| -> Vec<Span<'static>> {
        vec![
            Span::raw(" "),
            Span::styled(row.to_string(), theme.brand().patch(theme.bold())),
        ]
    };
    let mut first = brand_row(&rows[0]);
    let mut second = brand_row(&rows[1]);
    let brand = Line::from(first.clone()).width();
    let version = format!("   v{}", env!("CARGO_PKG_VERSION"));
    let tagline = "   find it · explain it · you decide";
    if brand + version.chars().count() <= inner {
        first.push(Span::styled(version, theme.dim()));
    }
    if brand + tagline.chars().count() <= inner {
        second.push(Span::styled(tagline, theme.dim()));
    }
    let mut lines = vec![Line::from(first), Line::from(second)];
    match state.summary.as_ref().map(|s| &s.status) {
        None => {
            lines.push(Line::from(Span::styled(
                "  Loading your index…",
                theme.dim(),
            )));
            lines.push(Line::from(""));
        }
        Some(status) if status.root.is_none() => {
            lines.push(Line::from(Span::styled(
                "  Nothing scanned yet. Press r to count your gigabytes.",
                theme.dim(),
            )));
            lines.push(Line::from(""));
        }
        Some(status) => {
            let scope = status
                .root
                .as_deref()
                .map(clean)
                .map(|p| state.shorten_home(&p))
                .unwrap_or_default();
            let label = match status.last_report.as_ref().map(|r| r.state.as_str()) {
                Some("partial") => Span::styled(
                    format!(
                        " · partial ({} unreadable folders)",
                        status.last_report.as_ref().map_or(0, |r| r.errors)
                    ),
                    theme.warn(),
                ),
                Some("running") => Span::styled(" · a scan is running", theme.brand()),
                _ => Span::raw(""),
            };
            let scope = truncate_middle(&scope, (inner / 2).max(12));
            let room = inner.saturating_sub(2 + scope.chars().count() + label.width());
            let when = format!("  ·  scanned {}", ago(state.now, status.last_successful));
            // `entries` counts folders too, so it is not a number of files.
            let files = format!("  ·  {} entries", short_count(status.entries));
            let size = format!("  ·  {} indexed", bytes(status.unique_allocated));
            let (w, f, s) = (
                when.chars().count(),
                files.chars().count(),
                size.chars().count(),
            );
            let detail = if w + f + s <= room {
                format!("{when}{files}{size}")
            } else if w + s <= room {
                format!("{when}{size}")
            } else {
                when
            };
            lines.push(fit(
                Line::from(vec![
                    Span::styled(format!("  {scope}"), Style::new()),
                    Span::styled(detail, theme.dim()),
                    label,
                ]),
                inner,
            ));
            let gauge = inner.saturating_sub(70).clamp(10, 36);
            // Live numbers (read fresh from the filesystem) win over the scan-time sample.
            let disk = summary_volume(state).or_else(|| {
                status
                    .capacity
                    .zip(status.available)
                    .map(|(c, a)| (c, c.saturating_sub(a)))
            });
            lines.push(match disk {
                Some((cap, used_bytes)) if cap > 0 => {
                    let used = used_bytes as f64 / cap as f64;
                    let style = if used >= 0.9 {
                        theme.danger()
                    } else if used >= 0.7 {
                        theme.warn()
                    } else {
                        theme.brand()
                    };
                    let text = format!(" {} used of {}", bytes(used_bytes), bytes(cap));
                    let gauge = gauge
                        .min(inner.saturating_sub(7 + text.chars().count()))
                        .max(4);
                    let filled = bar(used, gauge).trim_end().to_string();
                    fit(
                        Line::from(vec![
                            Span::styled("  disk ", theme.dim()),
                            Span::styled(filled.clone(), style),
                            Span::styled(
                                "░".repeat(gauge.saturating_sub(filled.chars().count())),
                                theme.dim(),
                            ),
                            Span::styled(text, Style::new().patch(theme.bold())),
                        ]),
                        inner + 2,
                    )
                }
                _ => Line::from(Span::styled("  disk usage unknown", theme.dim())),
            });
        }
    }
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(theme.dim()),
        ),
        area,
    );
}

fn tabs(frame: &mut Frame<'_>, area: Rect, state: &AppState, theme: &Theme) {
    let marked = state.summary.as_ref().map_or(0, |s| s.marked.len());
    let line = |short: Option<usize>| {
        let mut spans = vec![Span::raw(" ")];
        for (i, tab) in Tab::ALL.iter().enumerate() {
            let mut name = match short {
                None => tab.name().to_string(),
                Some(n) => tab
                    .name()
                    .split(' ')
                    .next_back()
                    .unwrap_or("")
                    .chars()
                    .take(n)
                    .collect(),
            };
            if *tab == Tab::Trash && marked > 0 {
                name.push_str(&format!(" ({marked})"));
            }
            if *tab == state.tab {
                spans.push(Span::styled(
                    format!("{} {name}", i + 1),
                    theme.selected().underlined(),
                ));
            } else {
                spans.push(Span::styled(format!("{} {name}", i + 1), theme.dim()));
            }
            spans.push(Span::raw("  "));
        }
        Line::from(spans)
    };
    let width = usize::from(area.width);
    let chosen = [None, Some(usize::MAX), Some(5), Some(4)]
        .into_iter()
        .map(line)
        .find(|l| l.width() <= width + 2)
        .unwrap_or_else(|| fit(line(Some(4)), width));
    frame.render_widget(Paragraph::new(chosen), area);
}

fn status_line(state: &AppState, theme: &Theme) -> Line<'static> {
    let frame = FRAMES[state.tick % FRAMES.len()];
    let progress_line =
        |label: &str, done: u64, total: u64, left: f64, finishing: bool, rate: f64| {
            let mut spans = vec![Span::styled(format!(" {frame} {label} "), theme.accent())];
            let detail = if finishing {
                format!(
                    "finishing up: comparing, totalling folders, saving · ~{} left",
                    duration(left)
                )
            } else if total > 0 && done > 0 {
                let pct = (done as f64 / total as f64).min(1.0);
                for cell in muncher(pct, 12, state.tick) {
                    spans.push(Span::styled(cell.glyph(), theme.munch(cell)));
                }
                format!(
                    " {} / ~{} · ≤{:.0}% · {:.0}/s · ~{} left",
                    count(done),
                    short_count(total),
                    pct * 100.0,
                    rate,
                    duration(left)
                )
            } else {
                format!("{} entries · {:.0}/s", count(done), rate)
            };
            spans.push(Span::styled(detail, theme.dim()));
            Line::from(spans)
        };
    if let Some(scan) = &state.scan {
        let raw = scan.progress.load(Ordering::Relaxed);
        let done = raw & !omg_core::scanner::FINISHING;
        let secs = scan.started.elapsed().as_secs_f64().max(0.001);
        let finishing = scan.finishing_since.map(|t| t.elapsed().as_secs_f64());
        let walking = finishing.map_or(secs, |f| secs - f);
        let left = omg_core::scanner::eta(done, scan.total, walking, finishing);
        let mut line = progress_line(
            scan.label,
            done,
            scan.total,
            left,
            finishing.is_some(),
            done as f64 / walking.max(0.001),
        );
        line.spans.push(Span::styled(" (esc stops)", theme.dim()));
        return line;
    }
    if let Some(other) = &state.other {
        let left = omg_core::scanner::eta(
            other.progress,
            other.total,
            other.walking_secs,
            other.finishing_secs,
        );
        return progress_line(
            "Another omg scan is running",
            other.progress,
            other.total,
            left,
            other.finishing_secs.is_some(),
            other.progress as f64 / other.walking_secs.max(1.0),
        );
    }
    if let Some(since) = state.waiting {
        // The scan lock is held but no scan exists, so there is no progress to show: say what is
        // known (how long) and what happens next.
        let next = if state.pending_scan.is_some() {
            " · your scan starts after (esc cancels)"
        } else {
            ""
        };
        return Line::from(vec![
            Span::styled(
                format!(" {frame} Waiting for another omg task… "),
                theme.accent(),
            ),
            Span::styled(
                format!(
                    "{}s · no scan is running, usually cleaning up old scan data{next}",
                    since.elapsed().as_secs()
                ),
                theme.dim(),
            ),
        ]);
    }
    if let Some(busy) = &state.busy {
        return Line::from(vec![
            Span::styled(format!(" {frame} {busy}… "), theme.accent()),
            Span::styled(state.message.clone(), theme.dim()),
        ]);
    }
    let style = if state.message.starts_with('⚠') {
        theme.warn()
    } else {
        theme.dim()
    };
    Line::from(Span::styled(format!(" {}", state.message), style))
}

fn options_bar(frame: &mut Frame<'_>, area: Rect, state: &AppState, theme: &Theme) {
    let options: &[(&str, &str)] = if state.menu.is_some() {
        &[("↑↓", "choose"), ("⏎", "select"), ("esc", "cancel")]
    } else if state.plan.is_some() {
        &[("⏎", "record preview"), ("esc", "back")]
    } else {
        match state.tab {
            Tab::Overview => &[
                ("r", "scan"),
                ("2", "browse"),
                ("3", "findings"),
                ("4", "OMG Trash"),
                ("m", "options"),
            ],
            Tab::Browse => &[
                ("⏎", "open"),
                ("⌫", "up"),
                ("␣", "add / remove OMG Trash"),
                ("d", "delete…"),
                ("m", "options"),
            ],
            Tab::Findings => &[
                ("⏎", "details"),
                ("␣", "add / remove OMG Trash"),
                ("d", "delete…"),
                ("p", "preview"),
                ("t", "tier"),
            ],
            Tab::Trash => &[
                ("␣", "select"),
                ("d", "delete selected…"),
                ("D", "empty all…"),
                ("u", "remove from list"),
                ("U", "remove all…"),
                ("K", "keep from auto delete"),
            ],
            Tab::Deleted => &[
                ("j k", "move"),
                ("u", "remove line"),
                ("U", "clear log…"),
                ("m", "options"),
            ],
        }
    };
    let room = usize::from(area.width.saturating_sub(2));
    let mut spans = vec![Span::raw(" ")];
    let mut used = 1;
    for (key, label) in options {
        let danger = label.starts_with("delete") || label.starts_with("empty");
        if *key == "K" && !super::auto_on(state) {
            continue;
        }
        if danger && !super::delete_available() {
            continue;
        }
        let width = key.chars().count() + 2 + label.chars().count();
        if used + width > room {
            break;
        }
        used += width + 3;
        spans.push(Span::styled(
            format!(" {key} "),
            if danger {
                theme.danger()
            } else {
                theme.accent()
            }
            .patch(theme.bold()),
        ));
        spans.push(Span::styled(format!("{label}   "), theme.dim()));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(theme.dim()),
        ),
        area,
    );
}

fn menu_overlay(frame: &mut Frame<'_>, area: Rect, menu: &Menu, theme: &Theme) {
    let width = (area.width.saturating_sub(6)).min(76);
    let inner_width = usize::from(width.saturating_sub(2)).max(1);
    // The body is drawn one column in from each border, so wrapped lines keep the same margin.
    let text_width = inner_width.saturating_sub(2).max(1);
    let lines: Lines = menu
        .body
        .iter()
        .map(|(text, t)| Line::from(Span::styled(text.clone(), tone(theme, *t))))
        .collect();
    // Long lines wrap. Count them with a little slack for words that move to the next line, so the
    // box is tall enough; the choices have their own rows below and can never be pushed out.
    let wrapped: usize = lines
        .iter()
        .map(|line| {
            let w = line.width();
            if w <= text_width {
                1
            } else {
                w.div_ceil(text_width) + 1
            }
        })
        .sum();
    let choice_rows = menu.choices.len() + usize::from(!menu.body.is_empty());
    let height = (wrapped + choice_rows + 2).min(area.height.saturating_sub(2) as usize) as u16;
    let rect = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    };
    let mut choice_lines: Lines = vec![];
    if !menu.body.is_empty() {
        choice_lines.push(Line::from(""));
    }
    for (i, choice) in menu.choices.iter().enumerate() {
        let selected = i == menu.cursor;
        let label_style = if selected {
            theme.selected()
        } else {
            Style::new()
        }
        .patch(tone(theme, choice.tone));
        choice_lines.push(fit(
            Line::from(vec![
                Span::styled(if selected { " ❯ " } else { "   " }, theme.selected()),
                Span::styled(format!("{}. ", i + 1), theme.dim()),
                Span::styled(choice.label.clone(), label_style),
                Span::styled(
                    choice
                        .key
                        .map(|k| {
                            format!(
                                "   {}",
                                if k == ' ' {
                                    "space".into()
                                } else {
                                    k.to_string()
                                }
                            )
                        })
                        .unwrap_or_default(),
                    theme.dim(),
                ),
            ]),
            inner_width,
        ));
    }
    let border = match menu.tone {
        Tone::Danger => theme.danger(),
        Tone::Warn => theme.warn(),
        Tone::Normal => theme.accent(),
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(border)
        .title(Span::styled(
            format!(" {} ", menu.title),
            border.patch(theme.bold()),
        ));
    let inner = block.inner(rect);
    frame.render_widget(Clear, rect);
    if let Some(base) = theme.base() {
        frame.render_widget(Block::new().style(base), rect);
    }
    frame.render_widget(block, rect);
    let [body_area, choice_area] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(u16::try_from(choice_lines.len()).unwrap_or(u16::MAX)),
    ])
    .areas(inner);
    let body_area = Rect {
        x: body_area.x + 1,
        width: body_area.width.saturating_sub(2),
        ..body_area
    };
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body_area);
    frame.render_widget(Paragraph::new(choice_lines), choice_area);
}

fn overview(state: &AppState, theme: &Theme, width: usize) -> Lines {
    let mut out: Lines = vec![Line::from("")];
    let Some(summary) = &state.summary else {
        out.push(Line::from(Span::styled("  Loading…", theme.dim())));
        return out;
    };
    if summary.status.root.is_none() {
        out.push(Line::from(Span::styled(
            "  No index yet. Press r: scanning only reads metadata and never changes a file.",
            theme.dim(),
        )));
        return out;
    }
    out.push(Line::from(Span::styled(
        "  Shared clone/snapshot space is unknown; indexed bytes are not space-freed estimates.",
        theme.warn(),
    )));
    out.push(Line::from(Span::styled("  Biggest folders", theme.bold())));
    if !summary.rollups {
        out.push(Line::from(Span::styled(
            "  Folder totals need a fresh scan (press r).",
            theme.dim(),
        )));
    }
    let total = summary.top.iter().map(|c| c.allocated).sum::<u64>().max(1);
    let max = summary
        .top
        .iter()
        .map(|c| c.allocated)
        .max()
        .unwrap_or(1)
        .max(1);
    let bar_width = (width.saturating_sub(44)).clamp(8, 30);
    for child in summary.top.iter().take(8) {
        let filled = bar(child.allocated as f64 / max as f64, bar_width)
            .trim_end()
            .to_string();
        out.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(filled.clone(), theme.brand()),
            Span::styled(
                "·".repeat(bar_width.saturating_sub(filled.chars().count())),
                theme.dim(),
            ),
            Span::styled(
                format!(" {:>10}", child.allocated_label()),
                if child.incomplete {
                    theme.warn()
                } else {
                    theme.bold()
                },
            ),
            Span::styled(
                format!(" {:>4.0}%  ", child.allocated as f64 / total as f64 * 100.0),
                theme.dim(),
            ),
            Span::raw(truncate_middle(
                &name_of(&child.path),
                width.saturating_sub(bar_width + 22),
            )),
            Span::styled(
                if child.kind == "directory" { "/" } else { "" },
                theme.dim(),
            ),
        ]));
    }
    out.push(Line::from(""));
    let count_tier = |t: &str| {
        summary
            .findings
            .iter()
            .filter(|f| f.effective_tier == t)
            .count()
    };
    let explained: u64 = summary
        .findings
        .iter()
        .filter(|f| f.effective_tier != "protected")
        .map(|f| f.estimate)
        .sum();
    out.push(Line::from(vec![
        Span::styled("  Findings   ", theme.bold()),
        Span::styled(
            format!("● {} review  ", count_tier("review")),
            theme.tier("review"),
        ),
        Span::styled(
            format!("● {} info  ", count_tier("info")),
            theme.tier("info"),
        ),
        Span::styled(
            format!("● {} protected", count_tier("protected")),
            theme.tier("protected"),
        ),
        Span::styled(format!("   ≈ {} explained", bytes(explained)), theme.dim()),
    ]));
    let marked: u64 = summary.marked.iter().map(|m| m.allocated).sum();
    let freed = if summary.freed > 0 {
        format!(" · ≈ {} freed so far", bytes(summary.freed))
    } else {
        String::new()
    };
    out.push(Line::from(vec![
        Span::styled("  OMG Trash  ", theme.bold()),
        Span::styled(
            format!(
                "{} item(s) · ≈ {} waiting for your decision{freed}",
                summary.marked.len(),
                bytes(marked)
            ),
            theme.dim(),
        ),
    ]));
    if let Some(change) = summary.trend_delta {
        let (sign, style) = if change >= 0 {
            ("+", theme.warn())
        } else {
            ("−", theme.good())
        };
        out.push(Line::from(vec![
            Span::styled("  Growth     ", theme.bold()),
            Span::styled(
                format!(
                    "{sign}{} indexed in this scope over 30 days",
                    bytes(change.unsigned_abs())
                ),
                style,
            ),
        ]));
    }
    if !summary.grew.is_empty() {
        let grew: Vec<String> = summary
            .grew
            .iter()
            .map(|g| {
                format!(
                    "{} +{}",
                    truncate_middle(&omg_core::display_path(&g.path), 32),
                    bytes(g.change.unsigned_abs())
                )
            })
            .collect();
        out.push(Line::from(vec![
            Span::styled("  Grew       ", theme.bold()),
            Span::styled(
                format!("since the last scan: {}", grew.join(", ")),
                theme.warn(),
            ),
        ]));
    }
    out
}

fn browse(state: &AppState, theme: &Theme, width: usize, height: usize) -> Lines {
    let mut crumbs = vec![Span::styled("  ", theme.dim())];
    let root = state
        .summary
        .as_ref()
        .and_then(|s| s.root.as_ref())
        .map(|r| state.shorten_home(&r.display().to_string()))
        .unwrap_or_else(|| "/".into());
    crumbs.push(Span::styled(root, Style::new()));
    for part in state.dir.split(|&b| b == b'/').filter(|p| !p.is_empty()) {
        crumbs.push(Span::styled(" › ", theme.dim()));
        crumbs.push(Span::styled(clean(part), Style::new()));
    }
    let Some(view) = state.current_dir() else {
        return vec![
            Line::from(crumbs),
            Line::from(""),
            Line::from(Span::styled("  Loading…", theme.dim())),
        ];
    };
    if let Some(total) = &view.total {
        crumbs.push(Span::styled(
            format!(
                "   {}{} · {} files",
                if total.incomplete { "≥ " } else { "" },
                bytes(total.allocated),
                short_count(total.files)
            ),
            theme.bold(),
        ));
    }
    let mut out: Lines = vec![Line::from(crumbs), Line::from("")];
    if view.children.is_empty() {
        out.push(Line::from(Span::styled(
            "  (empty, or folder totals need a fresh scan)",
            theme.dim(),
        )));
        return out;
    }
    let marked: Vec<&[u8]> = state
        .summary
        .as_ref()
        .map(|s| s.marked.iter().map(|m| m.path.as_slice()).collect())
        .unwrap_or_default();
    let max = view
        .children
        .iter()
        .map(|c| c.allocated)
        .max()
        .unwrap_or(1)
        .max(1);
    let bar_width = (width.saturating_sub(28) / 3).clamp(4, 24);
    let visible = height.saturating_sub(2).max(1);
    let start = scroll_start(state, view.children.len(), visible);
    for (n, child) in view.children.iter().enumerate().skip(start).take(visible) {
        let selected = n == state.cursor;
        let in_trash = marked.contains(&child.path.as_slice());
        let flag = if in_trash {
            Span::raw("")
        } else {
            match view.marks.get(n) {
                Some(super::worker::RowMark::Locked(_)) => Span::styled(" 🔒", theme.dim()),
                Some(super::worker::RowMark::Warn(_)) => Span::styled(" ⚠", theme.warn()),
                Some(super::worker::RowMark::Regenerable) => {
                    Span::styled(" ♻ regenerable", theme.good())
                }
                _ => Span::raw(""),
            }
        };
        let files = Span::styled(
            if child.kind != "directory" || child.excluded {
                String::new()
            } else if child.incomplete && child.files == 0 && child.dirs == 0 {
                "  unreadable".into()
            } else if child.incomplete {
                format!("  {} files · incomplete", short_count(child.files))
            } else {
                format!("  {} files", short_count(child.files))
            },
            if child.incomplete {
                theme.warn()
            } else {
                theme.dim()
            },
        );
        let filled = bar(child.allocated as f64 / max as f64, bar_width)
            .trim_end()
            .to_string();
        out.push(Line::from(vec![
            Span::styled(if selected { "❯ " } else { "  " }, theme.selected()),
            Span::styled(filled.clone(), theme.brand()),
            Span::styled(
                " ".repeat(bar_width.saturating_sub(filled.chars().count())),
                Style::new(),
            ),
            Span::styled(
                format!(" {:>11}  ", child.allocated_label()),
                if child.incomplete {
                    theme.warn()
                } else if child.excluded {
                    theme.dim()
                } else {
                    theme.bold()
                },
            ),
            Span::styled(
                format!(
                    "{}{}",
                    truncate_middle(
                        &name_of(&child.path),
                        width
                            .saturating_sub(bar_width + 17 + files.width() + flag.width())
                            .max(10)
                    ),
                    if child.kind == "directory" { "/" } else { "" }
                ),
                path_style(
                    if selected {
                        theme.selected()
                    } else {
                        Style::new()
                    },
                    in_trash,
                    theme,
                ),
            ),
            files,
            flag,
        ]));
    }
    out
}

fn findings(state: &AppState, theme: &Theme, width: usize, height: usize) -> Lines {
    let rows = visible_findings(state);
    let total: u64 = rows
        .iter()
        .filter(|f| f.effective_tier != "protected")
        .map(|f| f.estimate)
        .sum();
    let mut out: Lines = vec![Line::from(vec![
        Span::styled(
            format!("  {} item(s) · ≈ {}", rows.len(), bytes(total)),
            theme.bold(),
        ),
        Span::styled(
            format!(
                "   tier filter: {} · protected items not counted in the size",
                ["all", "review", "info", "protected"][state.tier]
            ),
            theme.dim(),
        ),
    ])];
    if state.summary.is_none() {
        out.push(Line::from(Span::styled("  Loading…", theme.dim())));
        return out;
    }
    if rows.is_empty() {
        out.push(Line::from(Span::styled(
            "  No findings here. OMG reports known developer caches and large files.",
            theme.dim(),
        )));
        return out;
    }
    if state.details
        && let Some(f) = rows.get(state.cursor)
    {
        return details(f, state.now, theme);
    }
    let visible = (height.saturating_sub(1) / 2).max(1);
    let start = scroll_start(state, rows.len(), visible);
    let marked: Vec<&[u8]> = state
        .summary
        .as_ref()
        .map(|s| s.marked.iter().map(|m| m.path.as_slice()).collect())
        .unwrap_or_default();
    for (n, f) in rows.iter().enumerate().skip(start).take(visible) {
        let selected = n == state.cursor;
        let in_trash = marked.contains(&f.entry.path.as_slice());
        out.push(Line::from(vec![
            Span::styled(if selected { "❯ " } else { "  " }, theme.selected()),
            Span::styled(
                format!("● {:<10}", f.effective_tier),
                theme.tier(&f.effective_tier),
            ),
            Span::styled(format!("{:>10}  ", bytes(f.estimate)), theme.bold()),
            Span::styled(
                truncate_middle(
                    &state.shorten_home(&state.absolute(&f.entry.path)),
                    width.saturating_sub(29),
                ),
                path_style(
                    if selected {
                        theme.selected()
                    } else {
                        Style::new()
                    },
                    in_trash,
                    theme,
                ),
            ),
        ]));
        out.push(fit(
            Line::from(Span::styled(
                format!("      {}", brief(&f.reason)),
                theme.dim(),
            )),
            width.saturating_sub(1),
        ));
    }
    out
}

/// The list shows only the gist of a reason; the details view keeps all of it.
fn brief(reason: &str) -> String {
    let first = reason.split(". ").next().unwrap_or(reason);
    let mut out = String::new();
    let mut depth = 0usize;
    for c in first.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let mut out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    for size in [", 50 MB or larger", ", 1 MB or larger", ", 1 GB or larger"] {
        out = out.replace(size, "");
    }
    out.trim_end_matches(['.', ',', ' ']).replace(" ,", ",")
}

fn details(f: &Finding, now: i64, theme: &Theme) -> Lines {
    let line = |label: &str, text: String| {
        Line::from(vec![
            Span::styled(format!("  {label:<13}"), theme.dim()),
            Span::raw(text),
        ])
    };
    let changed = match f.subtree.as_ref().map(|t| t.newest) {
        Some(newest) if newest > 0 => ago(now, Some(newest)),
        _ => "unknown".into(),
    };
    let changed_label = if f.rule.category == "build_artifacts" {
        "Last built"
    } else {
        "Last changed"
    };
    vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("  {}", f.rule.name),
            theme.accent().patch(theme.bold()),
        )),
        line("Tier", f.effective_tier.clone()),
        line("Why", f.reason.clone()),
        line(changed_label, changed),
        line("Evidence", f.evidence.clone()),
        line("Effects", f.rule.side_effects.clone()),
        line("Regenerates", f.rule.regeneration.clone()),
        line("Warnings", f.rule.warnings.join("; ")),
        line("Source", f.rule.source.clone()),
        Line::from(""),
        Line::from(Span::styled(
            if super::delete_available() {
                "  ⏎ back · space add/remove OMG Trash · d delete… · p dry-run preview"
            } else {
                "  ⏎ back · space add/remove OMG Trash · p dry-run preview"
            },
            theme.dim(),
        )),
    ]
}

fn trash(state: &AppState, theme: &Theme, width: usize, height: usize) -> Lines {
    let Some(summary) = &state.summary else {
        return vec![
            Line::from(""),
            Line::from(Span::styled("  Loading…", theme.dim())),
        ];
    };
    let total: u64 = summary.marked.iter().map(|m| m.allocated).sum();
    let mut out: Lines = vec![Line::from(vec![
        Span::styled(
            format!("  {} item(s) · ≈ {}", summary.marked.len(), bytes(total)),
            theme.bold(),
        ),
        Span::styled(
            "   saved paths only; nothing has been moved or deleted",
            theme.dim(),
        ),
    ])];
    let auto = summary.auto.settings.as_ref().filter(|a| a.active());
    if let Some(settings) = auto {
        out.push(Line::from(vec![
            Span::styled(
                format!(
                    "  Auto delete after {}: ",
                    super::period_name(settings.period_days)
                ),
                theme.warn(),
            ),
            Span::styled(super::auto_next_line(&summary.auto, state.now), theme.dim()),
            Span::styled("   K keeps an item out", theme.dim()),
        ]));
    }
    out.push(Line::from(""));
    if summary.marked.is_empty() {
        out.push(Line::from(Span::styled(
            "  Empty. In Browse or Findings press space to add something you want gone.",
            theme.dim(),
        )));
        return out;
    }
    let visible = height
        .saturating_sub(2 + usize::from(auto.is_some()))
        .max(1);
    let start = scroll_start(state, summary.marked.len(), visible);
    for (n, item) in summary.marked.iter().enumerate().skip(start).take(visible) {
        let selected = n == state.cursor;
        let check = if state.selected.contains(&item.id) {
            "◉ "
        } else {
            "○ "
        };
        out.push(Line::from(vec![
            Span::styled(if selected { "❯ " } else { "  " }, theme.selected()),
            Span::styled(check, theme.danger()),
            Span::styled(format!("{:>10}  ", bytes(item.allocated)), theme.bold()),
            Span::styled(
                truncate_middle(
                    &state.shorten_home(&state.absolute(&item.path)),
                    width.saturating_sub(30),
                ),
                if selected {
                    theme.selected()
                } else {
                    Style::new()
                },
            ),
            Span::styled(
                if let Some(tag) = auto
                    .and(summary.auto.standings.get(&item.id))
                    .map(|s| auto_tag(s, state.now))
                {
                    tag
                } else if let Some(warning) = &item.warning {
                    warning_tag(warning).into()
                } else {
                    "".into()
                },
                theme.warn(),
            ),
        ]));
    }
    out
}

fn warning_tag(warning: &str) -> &'static str {
    if warning.contains("Git repository") {
        "  ⚠ in a Git repo"
    } else if warning.contains("application's own data") {
        "  ⚠ application data"
    } else if warning.starts_with("project folder") {
        "  ⚠ old project"
    } else if warning.contains("iCloud") {
        "  ⚠ may sync with iCloud"
    } else {
        "  ⚠ see warning"
    }
}

fn auto_tag(standing: &omg_core::cleanup::auto::Standing, now: i64) -> Cow<'static, str> {
    use omg_core::cleanup::auto::Standing;
    match standing {
        Standing::Due => "  · auto delete: next run".into(),
        Standing::Waiting(at) => format!(
            "  · auto delete in {} day(s)",
            ((at - now).max(0) + 86_399) / 86_400
        )
        .into(),
        Standing::Held => "  · kept from auto delete".into(),
        Standing::NeedsPermission => "  · left for you".into(),
        Standing::ByHand => "  · delete by hand".into(),
        Standing::Changed(_) => "  · changed, waits again".into(),
        Standing::Unknown(_) => "  · not fully scanned, waits".into(),
    }
}

fn deleted(state: &AppState, theme: &Theme, width: usize, height: usize) -> Lines {
    let Some(summary) = &state.summary else {
        return vec![
            Line::from(""),
            Line::from(Span::styled("  Loading…", theme.dim())),
        ];
    };
    let total: u64 = summary.deleted.iter().map(|d| d.bytes).sum();
    let mut out: Lines = vec![
        Line::from(vec![
            Span::styled(
                format!("  {} deleted · ≈ {}", summary.deleted.len(), bytes(total)),
                theme.bold(),
            ),
            Span::styled(
                format!(
                    "   a text record only; lines older than {} days are removed automatically",
                    omg_core::index::DELETED_LOG_DAYS
                ),
                theme.dim(),
            ),
        ]),
        Line::from(""),
    ];
    if summary.deleted.is_empty() {
        out.push(Line::from(Span::styled(
            "  Nothing deleted in the last 20 days.",
            theme.dim(),
        )));
        return out;
    }
    let autos = summary
        .deleted
        .iter()
        .take_while(|d| d.source == "auto")
        .count();
    let headers = if autos > 0 { 2 } else { 0 };
    let visible = height.saturating_sub(2 + headers).max(1);
    let start = scroll_start(state, summary.deleted.len(), visible);
    for (n, record) in summary.deleted.iter().enumerate().skip(start).take(visible) {
        if autos > 0 && (n == start || n == autos) {
            let label = if n < autos {
                format!("  Auto-deleted ({autos})")
            } else {
                "  Deleted by you".into()
            };
            out.push(Line::from(Span::styled(label, theme.accent())));
        }
        let selected = n == state.cursor;
        let name = if record.source == "docker" {
            format!("Docker {}", clean(&record.path))
        } else {
            state.shorten_home(&clean(&record.path))
        };
        out.push(Line::from(vec![
            Span::styled(if selected { "❯ " } else { "  " }, theme.selected()),
            Span::styled(
                format!(
                    "{}  {:<9}",
                    date(record.at),
                    ago(state.now, Some(record.at))
                ),
                theme.dim(),
            ),
            Span::styled(format!("{:>10}  ", bytes(record.bytes)), theme.bold()),
            Span::styled(
                truncate_middle(&name, width.saturating_sub(42)),
                if selected {
                    theme.selected()
                } else {
                    Style::new()
                },
            ),
        ]));
    }
    out
}

fn plan_view(plan: &Plan, theme: &Theme) -> Lines {
    let mut out: Lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Dry-run preview: nothing will change",
            theme.accent().patch(theme.bold()),
        )),
        Line::from(format!(
            "  {} target(s) · {} estimate",
            plan.items.len(),
            bytes(plan.estimated)
        )),
        Line::from(""),
    ];
    for item in &plan.items {
        out.push(Line::from(Span::styled(
            format!("  {}", clean(&item.path)),
            theme.brand(),
        )));
        out.push(Line::from(Span::styled(
            format!("    {}", item.decision),
            theme.dim(),
        )));
    }
    out
}

fn help(theme: &Theme, wsl: bool) -> Lines {
    let row = |key: &str, text: &str| {
        Line::from(vec![
            Span::styled(format!("  {key:<12}"), theme.accent()),
            Span::raw(text.to_string()),
        ])
    };
    let mut out = vec![
        Line::from(""),
        Line::from(Span::styled("  Shortcuts (any key closes)", theme.bold())),
        row(
            "m",
            "options menu for the selected item and the app (also: theme auto, dark or light)",
        ),
        row(
            "1-5  Tab",
            "Overview · Browse · Findings · OMG Trash · Deleted",
        ),
        row("j k ↑ ↓", "move        PgUp/PgDn jump"),
        row("⏎ →  ⌫ ←", "open folder / details  ·  up one folder"),
        row(
            "space",
            "add / remove from OMG Trash (saves the path; nothing changes on disk)",
        ),
    ];
    if super::delete_available() {
        out.push(row(
            "d",
            "delete permanently… (always asks; cannot be undone)",
        ));
        out.push(row("D", "in OMG Trash: delete everything listed…"));
        out.push(row(
            "K",
            "in OMG Trash: keep an item from auto delete (set auto delete up in the menu, m)",
        ));
    }
    out.extend([
        row("u  U", "remove from OMG Trash  ·  remove everything (asks first)"),
        row("u  U", "in Deleted: remove a line  ·  clear the log (asks first)"),
        row(
            "capability",
            &format!(
                "permanent delete: {} · OS Trash: {}",
                omg_core::capability::platform_permanent_delete().as_str(),
                omg_core::capability::os_trash().as_str()
            ),
        ),
        row("r  R", "scan  ·  full rescan        esc stops a scan"),
        row("p i o t", "preview · show in file manager · tier filter"),
        Line::from(""),
        Line::from(Span::styled(
            "  Protected forever: .git, credentials, databases, disk images, anything outside your home.",
            theme.dim(),
        )),
    ]);
    if wsl {
        out.push(Line::from(Span::styled(
            "  WSL: deleting here frees space inside Linux; Windows (C:) gets it back only after the WSL virtual disk",
            theme.warn(),
        )));
        out.push(Line::from(Span::styled(
            "  is compacted, e.g. in PowerShell: wsl --manage <distro> --set-sparse true  (or Optimize-VHD).",
            theme.warn(),
        )));
    }
    out
}

fn summary_volume(state: &AppState) -> Option<(u64, u64)> {
    state.summary.as_ref().and_then(|s| s.volume)
}

#[cfg(test)]
mod tests {
    use super::warning_tag;

    #[test]
    fn trash_rows_name_the_warning_they_carry() {
        assert_eq!(
            warning_tag(
                "build/dependency folder of the Git repository at /h/x; its tool recreates it"
            ),
            "  ⚠ in a Git repo"
        );
        assert_eq!(
            warning_tag("part of an application's own data: the application may lose settings"),
            "  ⚠ application data"
        );
        assert_eq!(
            warning_tag("project folder untouched for 90 days; its local files go with it"),
            "  ⚠ old project"
        );
        assert_eq!(
            warning_tag("if Desktop and Documents sync with iCloud, this also removes it"),
            "  ⚠ may sync with iCloud"
        );
        assert_eq!(warning_tag("something new"), "  ⚠ see warning");
    }
}

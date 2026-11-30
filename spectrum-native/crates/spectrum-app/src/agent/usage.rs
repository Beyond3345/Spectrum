//! The usage row under the message box (2.8's `spectrumStats`): the thread's turns, steps and time; its
//! tokens with the cache's share and the cost; how full the model's context is. Each chip opens its figures.
//! A cost is the provider's own figure (US dollars), else an estimate at the user's price in Settings ›
//! Models in that price's currency, else at models.dev's in US dollars (AG5): summed apart by currency and
//! by reported or estimated, never converted or added across currencies, as 2.8 did.

use std::collections::BTreeMap;

use serde_json::Value;
use spectrum_ai::{Price, Usage};
use spectrum_core::settings::Currency;

use super::thread::{ChatMessage, StoredUsage};

#[derive(Debug, Clone, PartialEq)]
pub struct StatChip {
    pub key: &'static str,
    /// The chip's words, joined with " · ".
    pub text: Vec<String>,
    pub title: String,
    pub total: Option<String>,
    pub rows: Vec<(String, String)>,
    pub note: Option<String>,
    /// How full the context is (0–1), for its ring.
    pub ring: Option<f32>,
}

/// "1.2k", "34k", "1.5M".
#[allow(
    clippy::cast_precision_loss,
    reason = "token counts shown to one decimal"
)]
pub fn tokens(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..10_000 => format!("{:.1}k", n as f64 / 1e3),
        10_000..1_000_000 => format!("{}k", n / 1_000),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}

/// "12,345".
pub fn whole(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "8 s", "2 min 5 s", "1 h 4 min".
pub fn duration(ms: u64) -> String {
    let s = ms.div_ceil(1000);
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min {} s", s / 60, s % 60),
        _ => format!("{} h {} min", s / 3600, (s % 3600) / 60),
    }
}

/// `amount` in `currency` to its smallest unit (`US$0.42`, `JP¥12`); less than that is "under" it.
fn money(amount: f64, currency: Currency) -> String {
    let least = if currency.decimals() == 0 { 1. } else { 0.01 };
    if amount > 0. && amount < least {
        return format!("under {}", currency.price(least));
    }
    currency.price((amount / least).round() * least)
}

/// The user's own price for `model` in Settings › Models, when both its sides are set: in the price's
/// own currency (2.8 kept one on each price), else the pane's.
pub fn own_price(
    prices: &BTreeMap<String, Value>,
    currency: Currency,
    model: &str,
) -> Option<(Price, Currency)> {
    let p = prices.get(model)?;
    let side = |key: &str| p.get(key).and_then(Value::as_f64).filter(|n| *n >= 0.);
    let price = Price {
        input: side("input")?,
        output: side("output")?,
        context: None,
        cache_read: side("cached"),
        cache_write: None,
    };
    let currency = p
        .get("currency")
        .and_then(Value::as_str)
        .and_then(Currency::from_code)
        .unwrap_or(currency);
    Some((price, currency))
}

/// One cost summed: its currency, and whether the provider reported it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sum {
    currency: Currency,
    reported: bool,
    cost: f64,
}

/// Costs summed by currency and by reported or estimated: reported first, then each currency as first met.
fn sums(costs: impl IntoIterator<Item = Sum>) -> Vec<Sum> {
    let mut out: Vec<Sum> = Vec::new();
    for c in costs {
        match out
            .iter_mut()
            .find(|s| s.currency == c.currency && s.reported == c.reported)
        {
            Some(s) => s.cost += c.cost,
            None => out.push(c),
        }
    }
    out.sort_by_key(|s| !s.reported);
    out
}

/// The thread's chips: its saved replies' usage, then the turn running now (`live`). `price` looks up a
/// model's price and its currency (the user's own, else models.dev's in US dollars, with its context).
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    reason = "shares and percentages for display; the three chips side by side"
)]
pub fn stats(
    messages: &[ChatMessage],
    live: Option<StoredUsage>,
    model: &str,
    price: &dyn Fn(&str) -> Option<(Price, Currency)>,
) -> Vec<StatChip> {
    let replies: Vec<_> = messages
        .iter()
        .filter(|m| !m.user())
        .filter_map(|m| m.meta.as_ref())
        .filter(|m| m.usage.is_some())
        .collect();
    let mut turns: Vec<StoredUsage> = replies.iter().filter_map(|m| m.usage).collect();
    turns.extend(live);
    let Some(last) = turns.last().copied() else {
        return Vec::new();
    };
    let steps: usize = replies.iter().map(|m| m.steps.len()).sum();
    let busy: u64 = replies.iter().filter_map(|m| m.ms).sum();
    let timed = replies.iter().filter(|m| m.ms.is_some()).count().max(1) as u64;
    let (input, output, cache_read) = turns.iter().fold((0, 0, 0), |(i, o, c), u| {
        (i + u.input, o + u.output, c + u.cache_read)
    });
    let total = input + output;
    let hit = if input == 0 {
        0.
    } else {
        cache_read as f64 / input as f64
    };
    // the provider's own figure where it gave one, else an estimate at the price
    let price_now = price(model);
    let costs: Vec<Option<Sum>> = turns
        .iter()
        .map(|u| {
            u.cost
                .map(|cost| Sum {
                    currency: Currency::Usd,
                    reported: true,
                    cost,
                })
                .or_else(|| {
                    price_now.as_ref().map(|(p, currency)| {
                        let usage = Usage {
                            input: u.input,
                            output: u.output,
                            cache_read: u.cache_read,
                            cache_write: u.cache_write,
                            cost: None,
                        };
                        Sum {
                            currency: *currency,
                            reported: false,
                            cost: p.cost(&usage),
                        }
                    })
                })
        })
        .collect();
    let cost = costs
        .iter()
        .all(Option::is_some)
        .then(|| sums(costs.iter().flatten().copied()));
    let plural = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });

    let mut session = vec![plural(turns.len(), "turn")];
    let mut rows = vec![("Turns".to_owned(), turns.len().to_string())];
    if steps > 0 {
        session.push(plural(steps, "step"));
        rows.push(("Steps (tool calls)".into(), steps.to_string()));
    }
    if busy > 0 {
        session.push(duration(busy));
        rows.push(("Time working".into(), duration(busy)));
        rows.push(("Average per turn".into(), duration(busy / timed)));
    }
    rows.push((
        "Last turn".into(),
        format!("{} tok", whole(last.input + last.output)),
    ));
    let mut chips = vec![StatChip {
        key: "session",
        text: session,
        title: "Thread statistics".into(),
        total: None,
        rows,
        note: None,
        ring: None,
    }];

    let mut text = vec![format!("{} tok", tokens(total))];
    let mut rows = Vec::new();
    if hit >= 0.005 {
        text.push(format!("Cache {}%", (hit * 100.).round()));
        rows.push(("Cache hit".into(), format!("{}%", (hit * 100.).round())));
    }
    rows.push((
        "Uncached input".into(),
        format!("{} tok", whole(input - cache_read.min(input))),
    ));
    if cache_read > 0 {
        rows.push(("Cached input".into(), format!("{} tok", whole(cache_read))));
    }
    rows.push(("Output".into(), format!("{} tok", whole(output))));
    let note = match cost {
        Some(sums) => {
            for s in &sums {
                let amount = money(s.cost, s.currency);
                text.push(if s.reported {
                    amount.clone()
                } else {
                    format!("est. {amount}")
                });
                rows.push((
                    if s.reported {
                        "Cost, as the provider reports it".into()
                    } else {
                        format!("Estimated cost ({})", s.currency.code())
                    },
                    amount,
                ));
            }
            let estimated = sums.iter().filter(|s| !s.reported).count();
            (estimated > 0).then(|| {
                format!(
                    "Estimated at your prices in Settings › Models, or models.dev’s in US dollars where you set none{}. The provider’s bill may differ.",
                    if estimated > 1 {
                        ", in the currency of each price and not added together"
                    } else {
                        ""
                    }
                )
            })
        }
        None => Some(format!(
            "No cost is shown: set a price for {} in Settings › Models to see an estimate.",
            if model.is_empty() {
                "this model"
            } else {
                model
            }
        )),
    };
    chips.push(StatChip {
        key: "tokens",
        text,
        title: "Token usage".into(),
        total: Some(format!("{} tok", whole(total))),
        rows,
        note,
        ring: None,
    });

    if let Some(size) = price_now.and_then(|(p, _)| p.context).filter(|s| *s > 0)
        && last.context > 0
    {
        let full = (last.context as f64 / size as f64).min(1.);
        let percent = (full * 100.).round();
        chips.push(StatChip {
            key: "context",
            text: vec![format!("{percent}%")],
            title: format!("{percent}% of context used"),
            total: Some(format!("{} / {}", tokens(last.context), tokens(size))),
            rows: vec![
                (
                    "In the context".into(),
                    format!("{} tok", whole(last.context)),
                ),
                (
                    "Free space".into(),
                    format!("{} tok", whole(size.saturating_sub(last.context))),
                ),
            ],
            note: Some(if full >= 0.8 {
                "Nearly full: start a new thread for the next task.".into()
            } else {
                "At the last turn’s last model call, of the window models.dev gives for the model."
                    .into()
            }),
            ring: Some(full as f32),
        });
    }
    chips
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::thread::{Meta, StoredStep};

    #[test]
    fn chips_for_a_thread() {
        let reply = ChatMessage::new(
            false,
            "done",
            Some(Meta {
                usage: Some(StoredUsage {
                    input: 10_000,
                    output: 2_000,
                    cache_read: 5_000,
                    context: 60_000,
                    ..StoredUsage::default()
                }),
                steps: vec![StoredStep::default(), StoredStep::default()],
                ms: Some(65_000),
                ..Meta::default()
            }),
        );
        let price = |_: &str| {
            Some((
                Price {
                    input: 1.,
                    output: 2.,
                    context: Some(200_000),
                    cache_read: None,
                    cache_write: None,
                },
                Currency::Usd,
            ))
        };
        let chips = stats(&[reply], None, "m", &price);
        assert_eq!(chips[0].text, ["1 turn", "2 steps", "1 min 5 s"]);
        assert_eq!(chips[1].text[0], "12k tok");
        assert_eq!(chips[1].text[1], "Cache 50%");
        assert!(chips[1].text[2].starts_with("est. US$"));
        assert_eq!(chips[2].text, ["30%"]);
        assert_eq!(stats(&[], None, "m", &price), Vec::new());
        assert_eq!(whole(1_234_567), "1,234,567");
        assert_eq!(tokens(1_500), "1.5k");
    }

    /// AG5: a reported cost and estimates in two currencies are three figures, never one sum.
    #[test]
    fn costs_are_summed_apart_by_currency() {
        let reply = |cost: Option<f64>| {
            ChatMessage::new(
                false,
                "done",
                Some(Meta {
                    usage: Some(StoredUsage {
                        input: 1_000_000,
                        output: 0,
                        cost,
                        ..StoredUsage::default()
                    }),
                    ..Meta::default()
                }),
            )
        };
        let messages = [
            reply(Some(0.5)),
            reply(None),
            reply(Some(0.25)),
            reply(None),
        ];
        let mut prices = BTreeMap::new();
        prices.insert(
            "m".to_owned(),
            serde_json::json!({ "input": 3.1, "output": 9, "currency": "CNY" }),
        );
        let price = |m: &str| own_price(&prices, Currency::Aud, m);
        let chips = stats(&messages, None, "m", &price);
        assert_eq!(chips[1].text[1..], ["US$0.75", "est. CN¥6.20"]);
        assert!(
            chips[1]
                .rows
                .iter()
                .any(|(k, v)| k == "Estimated cost (CNY)" && v == "CN¥6.20")
        );
        // the pane's currency where the price names none; a price with a side missing isn't one
        prices.insert(
            "n".to_owned(),
            serde_json::json!({ "input": 1, "output": 1 }),
        );
        prices.insert("half".to_owned(), serde_json::json!({ "input": 1 }));
        assert_eq!(
            own_price(&prices, Currency::Aud, "n").map(|p| p.1),
            Some(Currency::Aud)
        );
        assert_eq!(own_price(&prices, Currency::Aud, "half"), None);
        assert_eq!(money(0.004, Currency::Usd), "under US$0.01");
        assert_eq!(money(12.4, Currency::Jpy), "JP¥12");
        let none = stats(&[reply(None)], None, "x", &|_: &str| None);
        assert!(
            none[1]
                .note
                .as_deref()
                .unwrap()
                .contains("Settings › Models")
        );
    }
}

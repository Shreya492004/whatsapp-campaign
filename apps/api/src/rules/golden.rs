//! Runs the shared golden fixtures (`shared/fixtures/*.json`) against the
//! Rust ports. The web app runs the same files with Vitest.

use std::collections::HashMap;

use serde_json::Value;

use crate::rules::audience::{
    fill_placeholders, resolve_audience, resolve_source, summarize, Audience,
};
use crate::rules::csv;
use crate::rules::phone::{is_valid_email, is_valid_phone, mask_phone, normalize_phone};
use crate::rules::segments::{
    matches_condition, matches_groups, validate_groups, FieldDef, Groups, RuleContact,
    SegmentCondition,
};

fn load(name: &str) -> Value {
    let path = format!(
        "{}/../../shared/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
        .unwrap()
}

fn contacts() -> HashMap<String, RuleContact> {
    serde_json::from_value(load("segments.json")["contacts"].clone()).unwrap()
}

fn from<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

#[test]
fn segment_conditions() {
    let f = load("segments.json");
    let people = contacts();
    for (i, case) in f["conditions"].as_array().unwrap().iter().enumerate() {
        let c = &people[case["contact"].as_str().unwrap()];
        let cond: SegmentCondition = from(&case["condition"]);
        assert_eq!(
            matches_condition(c, &cond),
            case["expected"].as_bool().unwrap(),
            "condition case {i}: {case}"
        );
    }
}

#[test]
fn segment_groups() {
    let f = load("segments.json");
    let people = contacts();
    for (i, case) in f["groups"].as_array().unwrap().iter().enumerate() {
        let c = &people[case["contact"].as_str().unwrap()];
        let groups: Groups = from(&case["groups"]);
        assert_eq!(
            matches_groups(c, &groups),
            case["expected"].as_bool().unwrap(),
            "group case {i}"
        );
    }
}

#[test]
fn segment_validation() {
    let v = &load("segments.json")["validate"];
    let fields: Vec<FieldDef> = from(&v["fields"]);
    let tag_ids: Vec<String> = v["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap().to_owned())
        .collect();
    for (i, case) in v["cases"].as_array().unwrap().iter().enumerate() {
        let groups: Groups = from(&case["groups"]);
        let got = validate_groups(&groups, &fields, &tag_ids).err();
        assert_eq!(got.as_deref(), case["error"].as_str(), "validate case {i}");
    }
}

#[test]
fn audience_and_text() {
    let f = load("audience.json");
    let people = contacts();
    for case in f["resolveSource"].as_array().unwrap() {
        let c = &people[case["contact"].as_str().unwrap()];
        let got = resolve_source(
            c,
            case["source"].as_str().unwrap(),
            case["fallback"].as_str().unwrap(),
        );
        assert_eq!(got, case["expected"].as_str().unwrap(), "{case}");
    }
    for case in f["fillPlaceholders"].as_array().unwrap() {
        let values: HashMap<u32, String> = case["values"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.parse().unwrap(), v.as_str().unwrap().to_owned()))
            .collect();
        assert_eq!(
            fill_placeholders(case["text"].as_str().unwrap(), &values),
            case["expected"].as_str().unwrap(),
            "{case}"
        );
    }

    let names = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap().to_owned())
            .collect()
    };
    let s = &f["summarize"];
    let list: Vec<&RuleContact> = names(&s["contacts"]).iter().map(|n| &people[n]).collect();
    assert_eq!(
        serde_json::to_value(summarize(list)).unwrap(),
        s["expected"]
    );

    let ra = &f["resolveAudience"];
    let order = names(&ra["contacts"]);
    let list: Vec<RuleContact> = order.iter().map(|n| people[n].clone()).collect();
    let segments: HashMap<String, Groups> = ra["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["id"].as_str().unwrap().to_owned(), from(&s["groups"])))
        .collect();
    for case in ra["cases"].as_array().unwrap() {
        let audience: Audience = from(&case["audience"]);
        let got: Vec<String> = resolve_audience(&audience, &list, &segments)
            .into_iter()
            .map(|i| order[i].clone())
            .collect();
        assert_eq!(got, names(&case["expected"]), "{case}");
    }
}

#[test]
fn phones_emails_and_csv() {
    let f = load("audience.json");
    for case in f["maskPhone"].as_array().unwrap() {
        assert_eq!(
            mask_phone(case["phone"].as_str().unwrap()),
            case["expected"].as_str().unwrap(),
            "{case}"
        );
    }
    for case in f["normalizePhone"].as_array().unwrap() {
        assert_eq!(
            normalize_phone(case["phone"].as_str().unwrap()),
            case["expected"].as_str().unwrap()
        );
    }
    for case in f["isValidPhone"].as_array().unwrap() {
        assert_eq!(
            is_valid_phone(case["phone"].as_str().unwrap()),
            case["expected"].as_bool().unwrap(),
            "{case}"
        );
    }
    for case in f["isValidEmail"].as_array().unwrap() {
        assert_eq!(
            is_valid_email(case["email"].as_str().unwrap()),
            case["expected"].as_bool().unwrap(),
            "{case}"
        );
    }
    for case in f["parseCsv"].as_array().unwrap() {
        let expected: Vec<Vec<String>> = from(&case["expected"]);
        assert_eq!(
            csv::parse(case["text"].as_str().unwrap()),
            expected,
            "{case}"
        );
    }
    for case in f["toCsv"].as_array().unwrap() {
        let header: Vec<String> = from(&case["header"]);
        let rows: Vec<Vec<String>> = from(&case["rows"]);
        assert_eq!(
            csv::to_csv(&header, &rows),
            case["expected"].as_str().unwrap()
        );
    }
}

fn template_input(patch: &Value) -> crate::rules::templates::TemplateInput {
    let mut base = load("templates.json")["base"].clone();
    for (k, v) in patch.as_object().unwrap() {
        base[k] = v.clone();
    }
    serde_json::from_value(base).unwrap()
}

#[test]
fn template_rules() {
    use crate::rules::templates::{clean, placeholders_in, validate_template};
    let f = load("templates.json");
    for case in f["placeholders"].as_array().unwrap() {
        let expected: Vec<u32> = from(&case["expected"]);
        assert_eq!(
            placeholders_in(case["text"].as_str().unwrap()),
            expected,
            "{case}"
        );
    }
    for case in f["validate"].as_array().unwrap() {
        let expected: Vec<String> = from(&case["errors"]);
        assert_eq!(
            validate_template(&template_input(&case["input"])),
            expected,
            "{}",
            case["name"]
        );
    }
    for case in f["clean"].as_array().unwrap() {
        let cleaned = serde_json::to_value(clean(template_input(&case["input"]))).unwrap();
        for (k, v) in case["expected"].as_object().unwrap() {
            assert_eq!(&cleaned[k], v, "{} / {k}", case["name"]);
        }
    }
}

#[test]
fn inbox_rules() {
    use crate::rules::inbox::{
        fill_reply, is_overdue, is_window_open, mentions_in, waiting_since, MentionCandidate,
        WaitingMessage,
    };
    use chrono::{DateTime, Utc};
    let f = load("inbox.json");
    let now: DateTime<Utc> = f["now"].as_str().unwrap().parse().unwrap();
    let t = |v: &Value| v.as_str().map(|s| s.parse::<DateTime<Utc>>().unwrap());
    let members: Vec<MentionCandidate> = f["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| MentionCandidate {
            id: m["id"].as_str().unwrap(),
            name: m["name"].as_str().unwrap(),
            active: m["status"] == "active",
        })
        .collect();
    for c in f["mentions"].as_array().unwrap() {
        let expected: Vec<String> = from(&c["expected"]);
        assert_eq!(
            mentions_in(c["text"].as_str().unwrap(), &members),
            expected,
            "{c}"
        );
    }
    for c in f["window"].as_array().unwrap() {
        assert_eq!(
            is_window_open(t(&c["lastCustomerMessageAt"]), now),
            c["expected"].as_bool().unwrap(),
            "{c}"
        );
    }
    for c in f["waiting"].as_array().unwrap() {
        let msgs: Vec<WaitingMessage> = c["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| WaitingMessage {
                inbound: m["direction"] == "in",
                at: t(&m["at"]).unwrap(),
                author: m["author"].as_str(),
            })
            .collect();
        let got = waiting_since(
            c["status"].as_str().unwrap(),
            c["blocked"].as_bool().unwrap(),
            &msgs,
        );
        assert_eq!(got, t(&c["expected"]), "{c}");
    }
    for c in f["overdue"].as_array().unwrap() {
        assert_eq!(
            is_overdue(t(&c["since"]), c["target"].as_i64(), now),
            c["expected"].as_bool().unwrap(),
            "{c}"
        );
    }
    for c in f["fillReply"].as_array().unwrap() {
        assert_eq!(
            fill_reply(c["text"].as_str().unwrap(), c["name"].as_str()),
            c["expected"].as_str().unwrap(),
            "{c}"
        );
    }
}

#[test]
fn automation_rules() {
    use crate::rules::automation::{
        decide_route, keyword_matches, Candidate, RouteContact, Rule, Settings, Team,
    };
    let f = load("automation.json");
    for c in f["keywords"].as_array().unwrap() {
        let got = keyword_matches(
            c["message"].as_str().unwrap(),
            c["keyword"].as_str().unwrap(),
            c["match"].as_str().unwrap(),
        );
        assert_eq!(got, c["expected"].as_bool().unwrap(), "{c}");
    }
    let r = &f["routing"];
    let rules: Vec<Rule> = from(&r["rules"]);
    let teams: Vec<Team> = from(&r["teams"]);
    let members: Vec<Candidate> = r["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| Candidate {
            id: m["id"].as_str().unwrap().into(),
            name: m["name"].as_str().unwrap().into(),
            open: m["open"].as_i64().unwrap(),
        })
        .collect();
    for c in r["cases"].as_array().unwrap() {
        let settings: Settings = from(&c["settings"]);
        let tag_ids: Vec<String> = from(&c["contact"]["tagIds"]);
        let fields: HashMap<String, String> = from(&c["contact"]["fields"]);
        let (d, team) = decide_route(
            &rules,
            &settings,
            &teams,
            &members,
            &RouteContact {
                tag_ids: &tag_ids,
                fields: &fields,
            },
            c["message"].as_str().unwrap(),
        );
        let got = serde_json::json!({ "memberId": d.member_id, "ruleId": d.rule_id, "teamId": team, "reason": d.reason });
        assert_eq!(got, c["expected"], "{}", c["name"]);
    }
}

#[test]
fn chatbot_engine() {
    use crate::rules::chatbot::{
        answer, check_answer, fill_text, start, validate_bot, Bot, Ctx, SimContact,
    };
    let f = load("chatbot.json");
    let c = &f["ctx"];
    let pairs = |v: &Value, k: &str, n: &str| -> Vec<(String, String)> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| {
                (
                    x[k].as_str().unwrap().to_owned(),
                    x[n].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let ctx = Ctx {
        field_keys: pairs(&c["fields"], "key", "label"),
        tags: pairs(&c["tags"], "id", "name"),
        teams: pairs(&c["teams"], "id", "name"),
        members: vec![],
    };
    let bot: Bot = from(&f["bot"]);
    for run in f["runs"].as_array().unwrap() {
        let contact: SimContact = from(&run["contact"]);
        let mut st = start(&bot, contact, &ctx);
        for a in run["answers"].as_array().unwrap() {
            st = answer(
                &bot,
                st,
                a["text"].as_str().unwrap(),
                a["optionId"].as_str(),
                &ctx,
            );
        }
        let lines: Vec<Value> = st
            .lines
            .iter()
            .map(|l| serde_json::json!([l.from, l.text]))
            .collect();
        assert_eq!(
            Value::Array(lines),
            run["expected"]["lines"],
            "{}",
            run["name"]
        );
        assert_eq!(
            st.waiting_at.as_deref(),
            run["expected"]["waitingAt"].as_str(),
            "{}",
            run["name"]
        );
        assert_eq!(st.done, run["expected"]["done"].as_bool().unwrap());
        let expected: SimContact = from(&run["expected"]["contact"]);
        assert_eq!(st.contact, expected, "{}", run["name"]);
    }
    for case in f["checkAnswer"].as_array().unwrap() {
        assert_eq!(
            check_answer(
                case["value"].as_str().unwrap(),
                case["validation"].as_str().unwrap()
            ),
            case["expected"].as_bool().unwrap(),
            "{case}"
        );
    }
    for case in f["fillText"].as_array().unwrap() {
        let contact: SimContact = from(&case["contact"]);
        assert_eq!(
            fill_text(case["text"].as_str().unwrap(), &contact),
            case["expected"].as_str().unwrap()
        );
    }
    let v = &f["validate"];
    let broken: Bot = from(
        &serde_json::json!({ "name": v["bot"]["name"], "trigger": v["bot"]["trigger"], "blocks": v["bot"]["blocks"], "connections": v["bot"]["connections"] }),
    );
    let issues: Vec<Value> = validate_bot(&broken, &ctx)
        .iter()
        .map(|i| serde_json::json!([i.level, i.block_id, i.message]))
        .collect();
    assert_eq!(Value::Array(issues), v["expected"]);
}

#[test]
fn sequence_rules() {
    use crate::rules::sequences::{
        advance, describe_delay, hold_shift_ms, step_offset_ms, StepTiming,
    };
    use chrono::{DateTime, Utc};
    let f = load("sequences.json");
    let t = |v: &Value| v.as_str().map(|s| s.parse::<DateTime<Utc>>().unwrap());
    let steps: Vec<StepTiming> = from(&f["steps"]);
    let offsets: Vec<i64> = from(&f["offsets"]);
    let describe: Vec<String> = from(&f["describe"]);
    for i in 0..steps.len() {
        assert_eq!(step_offset_ms(&steps, i), offsets[i]);
        assert_eq!(describe_delay(&steps[i], i), describe[i]);
    }
    for c in f["describeExtra"].as_array().unwrap() {
        let step: StepTiming = from(&c["step"]);
        assert_eq!(
            describe_delay(&step, c["index"].as_u64().unwrap() as usize),
            c["expected"].as_str().unwrap()
        );
    }
    for c in f["advance"].as_array().unwrap() {
        let e = &c["e"];
        let got = advance(
            t(&e["enrolledAt"]).unwrap(),
            e["shiftMs"].as_i64().unwrap(),
            e["sent"].as_u64().unwrap() as usize,
            &steps,
            t(&c["now"]).unwrap(),
            t(&c["replyAt"]),
        );
        let got = serde_json::json!({ "sent": got.sent, "status": got.status, "exitReason": got.exit_reason });
        assert_eq!(got, c["expected"], "{}", c["name"]);
    }
    for c in f["hold"].as_array().unwrap() {
        let e = &c["e"];
        let got = hold_shift_ms(
            t(&e["enrolledAt"]).unwrap(),
            e["shiftMs"].as_i64().unwrap(),
            e["sent"].as_u64().unwrap() as usize,
            &steps,
            t(&c["at"]).unwrap(),
        );
        assert_eq!(got, c["expected"].as_i64().unwrap(), "{c}");
    }
}

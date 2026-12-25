use super::*;
use crate::tests::sample;
use serde_json::Value;

/// What the web client's own functions answer, by `ui-app/ai.js` run in node.
fn web() -> Value {
    serde_json::from_str(include_str!("web.json")).unwrap()
}

fn t(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

#[test]
fn a_sheet_shown_as_one_is_sent_as_its_cells_and_its_source_as_it_is() {
    let raw = sheet::from_csv("seven\n").unwrap();
    let ctx = |visual| Ctx { has_doc: true, kind: "fods".into(), raw: raw.clone(), visual, ..Ctx::default() };
    assert_eq!(ctx(false).content(), raw.as_str());
    assert_eq!(ctx(true).content().trim(), "seven");
}

#[test]
fn what_is_sent_is_what_the_web_client_sends() {
    for c in web()["build"].as_array().unwrap() {
        let x = &c["ctx"];
        let ctx = Ctx {
            has_doc: x.is_object(),
            mode: if x["mode"] == "grub" { "grub" } else { "page" },
            path: t(&x["path"]),
            title: t(&x["title"]),
            kind: t(&x["kind"]),
            raw: t(&x["content"]),
            editable: x["editable"] == true,
            selection: x["selection"].is_object().then(|| Sel { at: 0..0, text: t(&x["selection"]["text"]) }),
            ship: t(&x["ship"]),
            ..Ctx::default()
        };
        let on = |v: &Value| v == true;
        let turns: Vec<Turn> = c["turns"].as_array().unwrap().iter().map(|v| Turn { user: on(&v["user"]), content: t(&v["content"]), doc_key: t(&v["doc"]), guarded: on(&v["guarded"]), failed: on(&v["failed"]), partial: on(&v["partial"]), ..Turn::default() }).collect();
        let w = &c["want"];
        let n = |k: &str| w[k].as_u64().unwrap() as usize;
        let want = Built {
            prompt: t(&w["prompt"]),
            history: w["history"].as_array().unwrap().iter().map(|h| (on(&h[0]), t(&h[1]))).collect(),
            doc_truncated: on(&w["doc_truncated"]),
            sel_truncated: on(&w["sel_truncated"]),
            shown: n("shown"),
            total: n("total"),
        };
        let got = build(Some(&ctx), &turns, c["prompt"].as_str().unwrap());
        assert!(got == want, "{}: {got:#?}\n{want:#?}", c["name"]);
        assert!(got.history.iter().all(|h| h.1.len() <= MAX_TURN) && got.history.len() <= MAX_TURNS, "{}", c["name"]);
    }
}

#[test]
fn a_reply_the_models_and_the_credit_are_read_as_the_web_client_reads_them() {
    let w = web();
    for c in w["blocks"].as_array().unwrap() {
        let got: Vec<Value> = blocks(c["text"].as_str().unwrap()).iter().map(|b| serde_json::json!([b.lang, b.text, b.explicit()])).collect();
        assert_eq!(Value::Array(got), c["want"], "{}", c["text"]);
    }
    for c in w["put"].as_array().unwrap() {
        let n = |v: &Value| v.as_u64().unwrap() as usize;
        let how = match c["mode"].as_str().unwrap() {
            "replace" => How::Replace,
            "insert" => How::Insert,
            "append" => How::Append,
            _ => How::ReplaceSelection,
        };
        let (text, at) = put(c["cur"].as_str().unwrap(), c["new"].as_str().unwrap(), how, c["sel"].is_array().then(|| n(&c["sel"][0])..n(&c["sel"][1])));
        assert_eq!(serde_json::json!([text, at.start, at.end]), c["want"], "{c}");
    }
    for c in w["models"].as_array().unwrap() {
        let (list, first) = models(&c["d"]);
        let list: Vec<Value> = list.iter().map(|m| serde_json::json!({ "id": m.0, "label": m.1 })).collect();
        assert_eq!(serde_json::json!({ "defaultModel": first, "models": list }), c["want"]);
    }
    for c in w["balance"].as_array().unwrap() {
        let (text, tone) = balance(c["st"].as_object());
        let tone = match tone {
            Tone::Muted => "muted",
            Tone::Good => "ok",
            Tone::Warn => "warn",
            Tone::Bad => "err",
        };
        assert_eq!(serde_json::json!({ "text": text, "tone": tone }), c["want"], "{c}");
    }
}

/// A page open on a ship that answers nothing.
fn page() -> App {
    let mut s = sample("welcome");
    s.conn = Some(Conn { url: "http://127.0.0.1:1".into(), cookie: String::new() });
    s.pane = Some(rpane::Tab::Ai);
    s
}

fn answer(s: &mut App, text: &str) {
    s.ai.hear(api::AiHeard::Event("delta".into(), serde_json::json!({ "text": text }).to_string()));
    s.ai.hear(api::AiHeard::Event("done".into(), "{}".into()));
}

fn asked(s: &App) -> &str {
    match &s.prompt {
        Some(Prompt::Ai(ask)) => ask.words().1,
        _ => "",
    }
}

#[test]
fn a_document_marked_sensitive_or_not_known_not_to_be_goes_only_after_a_yes() {
    let mut s = page();
    send(&mut s, "hi");
    assert!(s.ai.check.is_some() && s.ai.turns.is_empty(), "the ship is asked first");
    checked(&mut s, Err("away".into()));
    assert!(asked(&s).contains("could not be checked") && s.ai.turns.is_empty(), "{}", asked(&s));
    s.prompt = None;
    send(&mut s, "hi");
    checked(&mut s, Ok(true));
    assert!(asked(&s).contains("marked sensitive"));
    confirm(&mut s);
    assert_eq!(s.ai.turns.len(), 2);
    assert!(s.ai.turns[0].guarded && s.ai.turns[1].sent.is_some());
    answer(&mut s, "ok");
    assert!(s.ai.stream.is_none());
    // the yes stands for this document until the chat is begun again
    send(&mut s, "more");
    assert_eq!(s.ai.turns.len(), 4);
    answer(&mut s, "ok");
    // and what was said of it stays behind when it is not the document sent
    s.prefs.ai_no_doc = true;
    assert!(prior(&s.ai.turns, MAX_TURNS, "").is_empty());
    send(&mut s, "general");
    assert!(s.ai.turns[5].sent.is_none() && !s.ai.turns[4].guarded);
    new_chat(&mut s);
    s.prefs.ai_no_doc = false;
    send(&mut s, "hi");
    assert!(s.ai.check.is_some());
    // another document came in front meanwhile
    s.open.as_mut().unwrap().name = "other".into();
    checked(&mut s, Ok(false));
    assert!(s.ai.turns.is_empty() && s.note.contains("send cancelled"), "{}", s.note);
    // so it is with one another ship keeps, with no need to ask this one
    let name = s.open.as_ref().unwrap().name.clone();
    s.links.insert(name, api::LinkTo { host: "~nec".into(), path: "x".into(), mode: "write".into() });
    send(&mut s, "hi");
    assert!(s.ai.check.is_none() && asked(&s).contains("hosted on remote ship ~nec"));
}

#[test]
fn an_edit_goes_in_the_editor_and_undo_brings_back_the_text_before_it() {
    for rich in [false, true] {
        let mut s = page();
        s.prefs.edit_rich = rich;
        s.open.as_mut().unwrap().body = "# One\n\ntwo\n".into();
        send(&mut s, "fix");
        checked(&mut s, Ok(false));
        answer(&mut s, "Here:\n```lattice-edit\n# New\n\ntext\n```\n");
        let mut tx = Tx::default();
        apply(&mut s, 1, How::Replace, &mut tx);
        assert!(s.prompt.is_none() && s.editing, "{}", s.note);
        assert!(!s.edit.focused, "a key typed next would take the new text out");
        assert_eq!(s.rich, rich);
        assert_eq!(edited(&s).trim_end(), "# New\n\ntext");
        undo(&mut s, 1, false);
        assert_eq!(edited(&s), "# One\n\ntwo\n");
        assert!(s.ai.turns[1].applied.is_none());
        // changed since it was sent, it is asked about
        put_text(&mut s, "# Mine\n", 0..0).unwrap();
        apply(&mut s, 1, How::Replace, &mut tx);
        assert!(asked(&s).contains("after sending this prompt"), "{}", asked(&s));
        confirm(&mut s);
        assert_eq!(edited(&s).trim_end(), "# New\n\ntext");
        put_text(&mut s, "# Mine again\n", 0..0).unwrap();
        undo(&mut s, 1, false);
        assert!(asked(&s).contains("Revert anyway"));
        confirm(&mut s);
        assert_eq!(edited(&s), "# Mine\n");
    }
}

#[test]
fn a_selection_is_replaced_only_while_it_is_still_the_text_that_was_sent() {
    let mut s = page();
    s.prefs.edit_rich = false;
    s.open.as_mut().unwrap().body = "one two three\n".into();
    start_edit(&mut s);
    (s.edit.anchor, s.edit.focus) = (7, 4);
    send(&mut s, "fix");
    checked(&mut s, Ok(false));
    answer(&mut s, "```lattice-edit\nTWO\n```");
    let mut tx = Tx::default();
    apply(&mut s, 1, How::ReplaceSelection, &mut tx);
    assert_eq!(s.edit.text, "one TWO three\n");
    apply(&mut s, 1, How::ReplaceSelection, &mut tx);
    assert_eq!(s.edit.text, "one TWO three\n");
    assert!(s.note.contains("selected text changed"), "{}", s.note);
    // the editor's own undo takes it back too
    s.edit.undo();
    assert_eq!(s.edit.text, "one two three\n");
    s.ai.turns[1].doc_truncated = true;
    apply(&mut s, 1, How::Replace, &mut tx);
    assert!(asked(&s).contains("Replacing the whole document could overwrite unseen content"));
}

#[test]
fn an_answer_that_stops_short_says_so_and_is_left_out_of_what_is_sent_next() {
    let mut s = page();
    s.prefs.ai_no_doc = true;
    let ask = |s: &mut App, evs: &[(&str, &str)], end: api::AiHeard| {
        send(s, "q");
        for (n, d) in evs {
            s.ai.hear(api::AiHeard::Event((*n).into(), (*d).into()));
        }
        s.ai.hear(end);
        assert!(s.ai.stream.is_none(), "{end:?}", end = s.ai.turns.last());
        s.ai.turns.last().unwrap().clone()
    };
    use api::AiHeard::*;
    let a = ask(&mut s, &[], End);
    assert!(a.error && a.content.contains("before returning an answer"));
    let a = ask(&mut s, &[("delta", "half")], End);
    assert!(a.partial && a.truncated && a.content == "half");
    let a = ask(&mut s, &[("delta", "half")], Broke);
    assert!(a.partial && a.error_text.contains("interrupted"));
    let a = ask(&mut s, &[], Answer(402, r#"{"error":"no credit","status":{"configured":true}}"#.into()));
    assert!(a.error && a.empty_balance && a.content == "no credit" && balance(s.ai.status.as_ref()).0 == "Empty");
    let a = ask(&mut s, &[], Answer(500, "<html>".into()));
    assert_eq!(a.content, "AI request failed (HTTP 500).");
    let a = ask(&mut s, &[("error", r#"{"error":"over","code":402}"#)], End);
    assert!(a.empty_balance && a.content == "over");
    assert!(prior(&s.ai.turns, MAX_TURNS, "").is_empty());
    let a = ask(&mut s, &[], Answer(200, r#"{"answer":"yes","model":"m","usage":{"total_tokens":9}}"#.into()));
    assert!(!a.error && a.content == "yes" && a.model == "m" && a.tokens == Some(9));
    assert_eq!(prior(&s.ai.turns, MAX_TURNS, "").len(), 2);
    send(&mut s, "q");
    s.ai.stop();
    assert!(s.ai.stream.is_none() && s.ai.turns.last().unwrap().content == "Stopped.");
}

#[test]
fn a_reply_opens_only_web_addresses() {
    let mut s = page();
    for url in ["file:///etc/passwd", "/apps/lattice", "javascript:x", "urb://~zod/x", "é"] {
        s.note.clear();
        follow_web(&mut s, url, &mut Tx::default());
        assert!(s.note.contains("only web links"), "{url}");
    }
}

#[test]
fn the_chat_draws_with_and_without_a_document_and_opens_by_its_key() {
    fn pane(s: &App, _: &mut Cx<App>) -> El {
        right_pane(s, &Kit::neutral(true), &mut Vec::new())
    }
    let drawn = |s: App| {
        let mut rt = rune::Runtime::new(s, pane, (380.0, 800.0), rune::Env::default());
        rt.frame(0.0);
        rt.elements().iter().filter_map(|e| e.key.as_deref().map(str::to_owned)).collect::<Vec<_>>()
    };
    let has = |keys: &[String], k: &str| keys.iter().any(|x| x == k);
    let mut s = page();
    s.ai.turns = vec![
        Turn { user: true, content: "q".into(), ..Turn::default() },
        Turn { content: "```lattice-edit\nx\n```".into(), ..Turn::default() },
    ];
    let keys = drawn(s);
    assert!(["tab-ai", "tab-page", "ai-in", "ai-send", "ai-replace-1", "ai-copy-1"].iter().all(|k| has(&keys, k)), "{keys:?}");
    let mut s = page();
    s.open = None;
    assert!(inspector_relevant(&s) && usable(&s, "aichat"));
    let keys = drawn(s);
    assert!(has(&keys, "ai-empty") && has(&keys, "tab-ai") && !has(&keys, "tab-page"), "{keys:?}");
    // the key opens it, and pressed again puts it away
    let mut s = page();
    s.pane = None;
    s.global.viewport_w = 1440.0;
    s.inspector.set_open(false);
    toggle(&mut s, &mut Tx::default());
    assert!(s.inspector.is_open() && pane_now(&s) == rpane::Tab::Ai);
    toggle(&mut s, &mut Tx::default());
    assert!(!s.inspector.is_open());
}

#[test]
fn a_state_that_has_landed_is_taken_and_not_asked_for_again() {
    let mut s = page();
    s.conn = Some(api::Conn { url: "http://127.0.0.1:1".into(), cookie: String::new() });
    s.pane = Some(rpane::Tab::Ai);
    s.inspector.set_open(true);
    poll(&mut s);
    while s.ai.status_req.is_pending() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(poll(&mut s) && s.ai.status.is_some(), "the chat on screen asks, and keeps the answer");
    poll(&mut s);
    assert!(!s.ai.status_req.is_pending());
}

//! Port of gramps/gen/utils/test/callback_test.py

use std::cell::RefCell;
use std::rc::Rc;

use saga_db::callback::{Arg, ArgType, Callback};

type Received = Rc<RefCell<Vec<Arg>>>;

/// `fn(i, r=rl)`: append the argument.
fn recorder(rl: &Received) -> impl FnMut(&[Arg]) + 'static {
    let rl = rl.clone();
    move |args: &[Arg]| rl.borrow_mut().push(args[0].clone())
}

fn int(arg: &Arg) -> i64 {
    match arg {
        Arg::Int(i) => *i,
        other => panic!("not int: {other:?}"),
    }
}

/// Collects what `_warn` writes.
fn warnings(t: &Callback) -> Rc<RefCell<Vec<String>>> {
    let res = Rc::new(RefCell::new(Vec::new()));
    let r = res.clone();
    t.set_warn(Some(Box::new(move |s: &str| {
        r.borrow_mut().push(s.to_owned())
    })));
    res
}

#[test]
fn test_simple() {
    let t = Callback::new("TestSignals", &[("test-signal", Some(vec![ArgType::Int]))]);
    let rl: Received = Rc::default();
    t.connect("test-signal", recorder(&rl));
    t.emit("test-signal", &[Arg::Int(1)]);
    assert_eq!(rl.borrow().len(), 1, "No signal emitted");
    assert_eq!(int(&rl.borrow()[0]), 1, "Wrong argument recieved");
}

#[test]
fn test_exception_catch() {
    let t = Callback::new("TestSignals", &[("test-signal", Some(vec![ArgType::Int]))]);
    let rl: Received = Rc::default();
    let res = warnings(&t);
    // `borked` intentionally fails.
    t.connect("test-signal", |_: &[Arg]| {
        panic!("name 'rubish' is not defined")
    });
    t.connect("test-signal", recorder(&rl));
    t.emit("test-signal", &[Arg::Int(1)]);
    assert_eq!(rl.borrow().len(), 1, "No signal emitted");
    assert_eq!(int(&rl.borrow()[0]), 1, "Wrong argument received");
    assert!(res.borrow()[0].starts_with("Exception occurred in callback function."));
}

#[test]
fn test_disconnect() {
    let t = Callback::new("TestSignals", &[("test-signal", Some(vec![ArgType::Int]))]);
    let rl: Received = Rc::default();
    let key = t.connect("test-signal", recorder(&rl)).unwrap();
    t.emit("test-signal", &[Arg::Int(1)]);
    assert_eq!(rl.borrow().len(), 1, "No signal emitted");
    assert_eq!(int(&rl.borrow()[0]), 1, "Wrong argument recieved");
    t.disconnect(key);
    t.emit("test-signal", &[Arg::Int(1)]);
    assert_eq!(rl.borrow().len(), 1, "Callback not disconnected");
    assert_eq!(int(&rl.borrow()[0]), 1, "Callback not disconnected");
}

#[test]
fn test_noargs() {
    let t = Callback::new("TestSignals", &[("test-noargs", None)]);
    let rl: Rc<RefCell<Vec<i64>>> = Rc::default();
    let r = rl.clone();
    t.connect("test-noargs", move |_: &[Arg]| r.borrow_mut().push(1));
    t.emit("test-noargs", &[]);
    assert_eq!(rl.borrow().len(), 1, "No signal emitted");
    assert_eq!(rl.borrow()[0], 1, "Wrong argument recieved");
}

#[test]
fn test_no_callback() {
    let t = Callback::new("TestSignals", &[("test-noargs", None)]);
    t.emit("test-noargs", &[]);
}

#[test]
fn test_subclassing() {
    let test_signals: &[(&str, Option<Vec<ArgType>>)] =
        &[("test-signal", Some(vec![ArgType::Int]))];
    let test_signals_subclass: &[(&str, Option<Vec<ArgType>>)] =
        &[("test-sub-signal", Some(vec![ArgType::Int]))];
    let t = Callback::with_classes(
        "TestSignalsSubclass",
        &[test_signals_subclass, test_signals],
    );
    let rl: Received = Rc::default();
    t.connect("test-signal", recorder(&rl));
    t.emit("test-signal", &[Arg::Int(1)]);
    assert_eq!(rl.borrow().len(), 1, "No signal emitted");
    assert_eq!(int(&rl.borrow()[0]), 1, "Wrong argument recieved");
    t.connect("test-sub-signal", recorder(&rl));
    t.emit("test-sub-signal", &[Arg::Int(1)]);
    assert_eq!(rl.borrow().len(), 2, "No subclass signal emitted");
    assert_eq!(
        int(&rl.borrow()[1]),
        1,
        "Wrong argument recieved in subclass"
    );
}

#[test]
fn test_signal_block() {
    let t = Callback::new("TestSignals", &[("test-signal", Some(vec![ArgType::Int]))]);
    let rl: Received = Rc::default();
    t.connect("test-signal", recorder(&rl));
    t.emit("test-signal", &[Arg::Int(1)]);
    assert_eq!(rl.borrow().len(), 1, "No signal emitted");
    assert_eq!(int(&rl.borrow()[0]), 1, "Wrong argument recieved");
    Callback::disable_all_signals();
    t.emit("test-signal", &[Arg::Int(1)]);
    assert_eq!(rl.borrow().len(), 1, "Signal emitted while class blocked");
    Callback::enable_all_signals();
    t.emit("test-signal", &[Arg::Int(1)]);
    assert_eq!(rl.borrow().len(), 2, "Signals not class unblocked");
    t.disable_signals();
    t.emit("test-signal", &[Arg::Int(1)]);
    assert_eq!(
        rl.borrow().len(),
        2,
        "Signal emitted while instance blocked"
    );
    t.enable_signals();
    t.emit("test-signal", &[Arg::Int(1)]);
    assert_eq!(rl.borrow().len(), 3, "Signals not instance unblocked");
}

#[test]
fn test_type_checking() {
    let t = Rc::new(Callback::new(
        "TestSignals",
        &[
            ("test-int", Some(vec![ArgType::Int])),
            ("test-list", Some(vec![ArgType::List])),
            ("test-object", Some(vec![ArgType::Object])),
            ("test-str", Some(vec![ArgType::Str])),
            ("test-float", Some(vec![ArgType::Float])),
            ("test-dict", Some(vec![ArgType::Dict])),
            (
                "test-lots",
                Some(vec![
                    ArgType::Int,
                    ArgType::Str,
                    ArgType::List,
                    ArgType::Object,
                    ArgType::Float,
                ]),
            ),
        ],
    ));
    let object = Arg::Object(t.clone());
    let list = Arg::List(vec![Arg::Int(1), Arg::Int(2)]);
    let rl: Received = Rc::default();
    t.connect("test-int", recorder(&rl));
    t.emit("test-int", &[Arg::Int(1)]);
    assert!(matches!(rl.borrow()[0], Arg::Int(_)), "not int");
    t.connect("test-list", recorder(&rl));
    t.emit("test-list", std::slice::from_ref(&list));
    assert!(matches!(rl.borrow()[1], Arg::List(_)), "not list");
    t.connect("test-object", recorder(&rl));
    t.emit("test-object", std::slice::from_ref(&object));
    assert!(matches!(rl.borrow()[2], Arg::Object(_)), "not object");
    t.connect("test-float", recorder(&rl));
    t.emit("test-float", &[Arg::Float(2.3)]);
    assert!(matches!(rl.borrow()[3], Arg::Float(_)), "not float");
    t.connect("test-dict", recorder(&rl));
    t.emit("test-dict", &[Arg::Dict(vec![(Arg::Int(1), Arg::Int(2))])]);
    assert!(matches!(rl.borrow()[4], Arg::Dict(_)), "not dict");

    let rl: Received = Rc::default();
    t.connect("test-lots", recorder(&rl));
    t.emit(
        "test-lots",
        &[
            Arg::Int(1),
            Arg::Str("a".into()),
            list.clone(),
            object.clone(),
            Arg::Float(1.2),
        ],
    );
    assert!(matches!(rl.borrow()[0], Arg::Int(_)), "not lots");

    // This should fail because the type of arg1 is wrong.
    let res = warnings(&t);
    t.connect("test-lots", recorder(&rl));
    t.emit(
        "test-lots",
        &[
            Arg::Str("a".into()),
            Arg::Str("a".into()),
            list,
            object,
            Arg::Float(1.2),
        ],
    );
    assert_eq!(&res.borrow()[0][0..6], "Signal", "Type error not detected");
    t.set_warn(None);
}

#[test]
fn test_recursion_block() {
    let t = Rc::new(Callback::new(
        "TestSignals",
        &[("test-recursion", Some(vec![ArgType::class::<Callback>()]))],
    ));
    let res = warnings(&t);
    let me = Rc::downgrade(&t);
    t.connect("test-recursion", move |_: &[Arg]| {
        let cb = me.upgrade().unwrap();
        cb.emit("test-recursion", &[Arg::Object(cb.clone())]);
    });
    t.emit("test-recursion", &[Arg::Object(t.clone())]);
    assert_eq!(
        &res.borrow()[0][0..6],
        "Signal",
        "signal recursion not blocked"
    );
    t.disconnect_all();
}

#[test]
fn test_multisignal_recursion_block() {
    let callback = || Some(vec![ArgType::class::<Callback>()]);
    let t = Rc::new(Callback::new(
        "TestSignals",
        &[
            ("test-top", callback()),
            ("test-middle", callback()),
            ("test-bottom", callback()),
        ],
    ));
    let res = warnings(&t);
    for (signal, next) in [
        ("test-top", "test-middle"),
        ("test-middle", "test-bottom"),
        ("test-bottom", "test-top"),
    ] {
        let me = Rc::downgrade(&t);
        t.connect(signal, move |_: &[Arg]| {
            let cb = me.upgrade().unwrap();
            cb.emit(next, &[Arg::Object(cb.clone())]);
        });
    }
    t.emit("test-top", &[Arg::Object(t.clone())]);
    assert_eq!(
        &res.borrow()[0][0..6],
        "Signal",
        "multisignal recursion not blocked"
    );
    t.disconnect_all();
}

/// Saga's own: connecting to a signal the class does not declare gives no key, as Gramps returns `None`.
#[test]
fn connect_to_unknown_signal_gives_no_key() {
    let t = Callback::new("TestSignals", &[("test-signal", None)]);
    assert_eq!(t.connect("other", |_: &[Arg]| {}), None);
    let res = warnings(&t);
    t.emit("other", &[]);
    assert!(res.borrow()[0].starts_with("Attempt to emit to unknown signal: other"));
}

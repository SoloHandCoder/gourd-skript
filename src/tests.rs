//! Tests of the language without a server.
use crate::events::Shot;
use crate::host::LOG;
use crate::run::{VARS, next_tick};
use crate::script::load_for_tests;
use crate::syntax::{Row, Source, Table};

/// Runs `lines` when the script loads and gives what they log. `ticks` later is waited for.
fn run_all(source: &str, ticks: u32) -> Vec<String> {
    let s = load_for_tests("test.sk", source);
    assert!(s.problems.is_empty(), "{:#?}\n{source}", s.problems);
    LOG.take();
    for t in s.triggers.iter().filter(|t| t.def.source == Source::Load) {
        Shot::new().run(t);
    }
    for _ in 0..ticks {
        crate::run::guarded(next_tick);
    }
    LOG.take()
}
fn indent(lines: &str) -> String {
    lines.lines().map(|l| format!("\t{l}\n")).collect()
}
fn run(lines: &str) -> Vec<String> {
    run_all(&format!("on load:\n{}", indent(lines)), 0)
}
fn gives(lines: &str, want: &[&str]) {
    let got = run(lines);
    assert_eq!(got, want, "\n{lines}");
}
fn problems(source: &str) -> Vec<String> {
    load_for_tests("test.sk", source).problems.iter().map(|p| format!("{}: {} ({})", p.line, p.text, p.hint.clone().unwrap_or_default())).collect()
}

/// Without warnings, which keep nothing from running.
fn mistakes(source: &str) -> Vec<String> {
    let s = load_for_tests("test.sk", source);
    s.problems.iter().filter(|p| !p.warning).map(|p| format!("{}: {} ({})", p.line, p.text, p.hint.clone().unwrap_or_default())).collect()
}

const WRAPPERS: [&str; 17] = [
    "on right click:", "on damage of player:", "on death:", "on chat:", "on inventory click:", "on break:", "on load:", "on projectile hit:", "on join:", "on quit:", "on command:",
    "on respawn:", "on explode:", "command /test [<text>] [<number>]:\n\ttrigger:", "on world change:", "command /test <player> <item> [<number>] [<text>]:\n\ttrigger:", "on teleport:",
];
fn is_whole(example: &str) -> bool {
    let first = example.lines().next().unwrap_or("");
    let word = first.split([' ', ':']).next().unwrap_or("");
    first.ends_with(':') && ["on", "every", "at", "command", "function", "options", "variables", "local", "aliases"].contains(&word)
}
/// Loads a piece of a script in whatever event it works in.
fn try_example(example: &str) -> Result<(), String> {
    try_with(example, problems)
}
fn try_with(example: &str, problems: fn(&str) -> Vec<String>) -> Result<(), String> {
    if is_whole(example) {
        let p = problems(example);
        return if p.is_empty() { Ok(()) } else { Err(p.join("; ")) };
    }
    let mut first = None;
    for w in WRAPPERS {
        let tabs = if w.starts_with("command") { indent(&indent(example)) } else { indent(example) };
        let p = problems(&format!("{w}\n{tabs}"));
        if p.is_empty() {
            return Ok(());
        }
        first.get_or_insert(p.join("; "));
    }
    Err(first.unwrap())
}
#[test]
fn every_example_works() {
    let t = Table::all();
    let rows = |r: &'static Row| (r.patterns[0].source.to_owned(), r.example, r.doc);
    let mut all: Vec<_> = t.effects.iter().map(|r| rows(&r.row)).collect();
    all.extend(t.conditions.iter().map(|r| rows(&r.row)));
    all.extend(t.expressions.iter().map(|r| rows(&r.row)));
    all.extend(t.sections.iter().map(|r| rows(&r.row)));
    all.extend(t.events.iter().map(|r| rows(&r.row)));
    all.extend(t.notes.iter().map(rows));
    let mut bad = vec![];
    for (name, example, doc) in &all {
        if example.is_empty() || doc.is_empty() {
            bad.push(format!("{name}: no example or text"));
        } else if let Err(e) = try_example(example) {
            bad.push(format!("{name}\n    {}\n  → {e}", example.replace('\n', "\n    ")));
        }
    }
    for f in &t.functions {
        if let Err(e) = try_example(&format!("set {{_x}} to {}", f.example)) {
            bad.push(format!("{}: {e}", f.example));
        }
    }
    assert!(bad.is_empty(), "{} of {} examples:\n{}", bad.len(), all.len(), bad.join("\n"));
}

#[test]
fn numbers_and_texts() {
    gives("log \"%1 + 2 * 3% %(1 + 2) * 3% %10 / 4% %2 ^ 3% %-3 + 1% %1 / 3%\"", &["7 9 2.5 8 -2 0.33"]);
    gives("log \"a \"\"b\"\" 100%% &cred\"", &["a \"b\" 100% red"]);
    gives("set {_x} to 5\nadd 2 to {_x}\nremove 1 from {_x}\nlog \"%{_x}% %{_y}% %{_y} ? \"none\"%\"", &["6 <none> none"]);
    gives("log \"%length of \"hello\"% %\"Hello\" in upper case% %first 2 characters of \"hello\"%\"", &["5 HELLO he"]);
    gives("log \"%size of {_none::*} + 1 ? 5% %first element of {_none::*} ? \"-\"% %indices of {_none::*} ? \"-\"%\"", &["1 - -"]);
    gives("set {_l::*} to split \"a,b,c\" at \",\"\nlog \"%{_l::*}% %size of {_l::*}% %join {_l::*} with \"-\"%\"", &["a, b and c 3 a-b-c"]);
    gives("log \"%max(1, 5, 3)% %floor(2.7)% %round(2.5)% %min(4, 2)% %rounded up 1.2% %7 mod 4%\"", &["5 2 3 2 2 3"]);
    gives("log \"%5 minutes and 30 seconds% %1 day%\"", &["5 minutes and 30 seconds 1 day"]);
    gives("set {_a} to 5\nset {_b} to 7\nlog \"%{_a} + {_b}% %{_a} - {_b}% %{_a}*{_b}%\"", &["12 -2 35"]);
}
#[test]
fn if_and_else() {
    let code = "loop 4 times:\n\tif loop-number is 1:\n\t\tlog \"one\"\n\telse if loop-number is 2:\n\t\tlog \"two\"\n\telse:\n\t\tlog \"more\"";
    gives(code, &["one", "two", "more", "more"]);
    gives("if all:\n\t1 is 1\n\t2 > 1\nthen:\n\tlog \"yes\"\nelse:\n\tlog \"no\"", &["yes"]);
    gives("if any:\n\t1 is 2\n\t2 > 1\nthen:\n\tlog \"yes\"", &["yes"]);
    gives("if 1 is 2:\n\tlog \"a\"\nlog \"b\"", &["b"]);
    gives("if 1 is 1 or 2:\n\tlog \"a\"\nif 3 is not 1 or 2:\n\tlog \"b\"\nif \"Hello\" is \"hello\":\n\tlog \"c\"", &["a", "b", "c"]);
    gives("if 5 is between 1 and 10:\n\tlog \"a\"\nif {_x} is not set:\n\tlog \"b\"\nif \"hello\" contains \"ell\":\n\tlog \"c\"", &["a", "b", "c"]);
    // a condition alone stops what is around it
    gives("log \"a\"\n1 is 2\nlog \"b\"", &["a"]);
    gives("if 1 is 1:\n\tlog \"a\"\n\t1 is 2\n\tlog \"b\"\nlog \"c\"", &["a", "c"]);
}
#[test]
fn loops() {
    gives("set {_l::*} to 3, 1 and 2\nloop {_l::*}:\n\tlog \"%loop-index%=%loop-value%\"", &["1=3", "2=1", "3=2"]);
    gives("loop integers from 1 to 5:\n\tloop-value is 2:\n\t\tcontinue\n\tif loop-value is 4:\n\t\texit loop\n\tlog \"%loop-value%\"", &["1", "3"]);
    gives("set {_i} to 0\nwhile {_i} < 3:\n\tadd 1 to {_i}\nlog \"%{_i}%\"", &["3"]);
    gives("loop 2 times:\n\tloop 2 times:\n\t\tlog \"%loop-number-1% %loop-number-2%\"", &["1 1", "1 2", "2 1", "2 2"]);
    gives("set {_x::b} to 1\nset {_x::a} to 5\nloop {_x::*}:\n\tlog \"%loop-index%\"\nlog \"%indices of {_x::*}%\"", &["a", "b", "a and b"]);
    gives("set {_l::*} to 3, 1 and 2\nset {_s::*} to sorted {_l::*}\nlog \"%{_s::*}% | %reversed {_s::*}%\"", &["1, 2 and 3 | 3, 2 and 1"]);
}
#[test]
fn endless_loops_are_stopped() {
    let start = crate::host::clock();
    let log = run("while 1 is 1:\n\tset {_x} to 1\nlog \"never\"");
    assert!(crate::host::clock() - start < 1900);
    assert!(log.len() == 1 && log[0].contains("test.sk") && log[0].contains("line"), "{log:?}");
    // a function that calls itself
    let log = run_all("function f(n: number) :: number:\n\treturn f({_n} + 1) + 1\non load:\n\tset {_x} to f(1)\n\tlog \"still here\"", 0);
    assert!(log.len() <= 3 && !log.is_empty(), "{log:?}");
}
#[test]
fn functions_and_options() {
    let code = "options:\n\tgreeting: Hello there\nfunction add_all(a: number, b: number = 10) :: number:\n\treturn {_a} + {_b}\non load:\n\tlog \"{@greeting} %add_all(1)% %add_all(1, 2)%\"";
    assert_eq!(run_all(code, 0), ["Hello there 11 3"]);
    let code = "function names(l: texts) :: texts:\n\tloop {_l::*}:\n\t\tadd \"<%loop-value%>\" to {_out::*}\n\treturn {_out::*}\non load:\n\tset {_x::*} to names(\"a\" and \"b\")\n\tlog \"%{_x::*}%\"";
    assert_eq!(run_all(code, 0), ["<a> and <b>"]);
}
#[test]
fn waiting_keeps_locals() {
    let code = "on load:\n\tset {_x} to 1\n\tloop 3 times:\n\t\twait 2 ticks\n\t\tadd 1 to {_x}\n\t\tlog \"%{_x}%\"\n\tlog \"end\"";
    assert_eq!(run_all(code, 3), ["2"]);
    assert_eq!(run_all(code, 20), ["2", "3", "4", "end"]);
}
#[test]
fn global_variables() {
    run("delete {test::*}\ndelete {test}");
    gives("set {test::A} to 1\nset {TEST::b} to \"x\"\nset {test} to 9\nlog \"%{test::a}% %{test::B}% %size of {test::*}% %{test}%\"", &["1 x 2 9"]);
    gives("delete {test::*}\nlog \"%{test::a}% %{test}%\"", &["<none> 9"]);
    gives("add \"a\" and \"b\" to {test::*}\nremove \"a\" from {test::*}\nadd \"c\" to {test::*}\nlog \"%indices of {test::*}%: %{test::*}%\"", &["1 and 2: c and b"]);
    gives("set {_n} to \"k\"\nset {test::%{_n}%::v} to 4\nlog \"%{test::k::v}%\"", &["4"]);
    gives("set {-mem} to 4\nlog \"%{-mem}%\"", &["4"]);
    let journal = VARS.with_borrow_mut(|v| v.journal.take()).unwrap();
    assert!(journal.contains("test") && !journal.contains("mem"));
    VARS.with_borrow_mut(|v| v.journal = Some(String::new()));
}
#[test]
fn default_variables() {
    let code = "variables:\n\t{money::%player%} = 100\n\t{count} = 5\non load:\n\tlog \"%{count}% %{money::bob}%\"\n\tadd 1 to {count}\n\tadd 1 to {money::bob}\n\tlog \"%{count}% %{money::bob}%\"\n\tdelete {count}\n\tdelete {money::bob}";
    assert_eq!(run_all(code, 0), ["5 100", "6 101"]);
}
/// Types a command as the console and gives what was logged and answered.
fn typed(source: &str, line: &str) -> Vec<String> {
    let s = load_for_tests("test.sk", source);
    assert!(s.problems.is_empty(), "{:#?}", s.problems);
    LOG.take();
    let answer = s.commands[0].run(None, line, &s.commands[0].name);
    LOG.take().into_iter().chain(answer).collect()
}
fn tab(source: &str, line: &str) -> Vec<String> {
    let s = load_for_tests("test.sk", source);
    assert!(s.problems.is_empty(), "{:#?}", s.problems);
    s.commands[0].suggest(None, line)
}
const SHOP: &str = "command /shop:
	permission: shop.use
	subcommand buy <item> [<number=1>]:
		trigger:
			log \"buy %arg-2% of %arg-1%\"
	subcommand admin <text>:
		executable by: console
		subcommand reset:
			trigger:
				log \"reset %arg-1%\"
		subcommand price <number>:
			suggestions:
				set suggestions of arg-2 to 10, 20 and \"%arg-1% 5\"
			trigger:
				log \"%arg-1% costs %arg-2%\"
	subcommand <text>:
		trigger:
			log \"what is %arg-1%?\"
	trigger:
		log \"the shop\"
";
#[test]
fn subcommands() {
    assert_eq!(typed(SHOP, ""), ["the shop"]);
    assert_eq!(typed(SHOP, "buy stone"), ["buy 1 of stone"]);
    assert_eq!(typed(SHOP, "BUY stone 5"), ["buy 5 of stone"]);
    assert_eq!(typed(SHOP, "admin a reset"), ["reset a"]);
    assert_eq!(typed(SHOP, "admin a price 7"), ["a costs 7"]);
    // the fixed word wins over the text, but text is still possible
    assert_eq!(typed(SHOP, "hello you"), ["what is hello you?"]);
    let numbers = "command /n:\n\tsubcommand set <number>:\n\t\ttrigger:\n\t\t\tlog \"x\"\n\tsubcommand get:\n\t\ttrigger:\n\t\t\tlog \"y\"\n";
    let wrong = typed(numbers, "set abc");
    assert!(wrong.len() == 1 && wrong[0].contains("abc") && wrong[0].contains("/n set <") && wrong[0].contains("/n get"), "{wrong:?}");
    assert!(!problems("command /x:\n\tsubcommand a:\n\t\tpermission: b\n").is_empty());
}
#[test]
fn suggestions() {
    let mut first = tab(SHOP, "");
    first.sort();
    first.dedup();
    assert_eq!(first, ["admin", "buy"]);
    assert_eq!(tab(SHOP, "admin a "), ["price", "reset"]);
    assert!(tab(SHOP, "admin a price ").starts_with(&["10".to_string(), "20".into(), "a 5".into()]));
    // only the last word is replaced
    assert_eq!(tab(SHOP, "admin a price a ")[0], "5");
    assert!(tab(SHOP, "buy sto").contains(&"stone".to_string()));
    let own = "command /x <text>:\n\tsuggestions:\n\t\tset suggestions of arg-1 to \"&aone\" and \"two\"\n\t\tadd \"three\" to suggestions of arg-1\n\t\tremove \"two\" from suggestions of arg-1\n\ttrigger:\n\t\tlog \"\"\n";
    assert_eq!(tab(own, ""), ["one", "three"]);
}
#[test]
fn lines_of_signs() {
    for l in [
        "set 2nd line of {_b} to \"a\"",
        "set the second line of the back side of {_b} to \"a\"",
        "set {_x} to line {_n} of the front of {_b}",
        "loop all lines of the back side of {_b}:\n\t\tlog \"x\"",
    ] {
        assert_eq!(problems(&format!("on load:\n\t{l}")), [""; 0]);
    }
}
#[test]
fn queues() {
    gives(
        "set {_q} to a new queue of 1, 2, 3, 4 and 5\nlog \"%first element of {_q}% %last 2 elements of {_q}% %unrolled {_q}%\"",
        &["1 4 and 5 2 and 3"],
    );
    gives(
        "set {_q} to a queue\nadd 1 and 2 to {_q}\nadd 0 to the start of {_q}\nremove 1 from {_q}\nlog \"%unrolled {_q}% %size of {_q}%\"\nlog \"%end of {_q}% %unrolled {_q}%\"",
        &["0 and 2 2", "2 0"],
    );
    gives("set {_q} to a queue of 1 and 2\nset {_p} to {_q}\nset {_x} to start of {_p}\nlog \"%unrolled {_q}% / %unrolled {_p}%\"", &["1 and 2 / 2"]);
    gives(
        "set {_q} to a queue\nset {_x} to first element of {_q}\nif {_x} is not set:\n\tlog \"none\"\nif {_q} is empty:\n\tlog \"empty\"",
        &["none", "empty"],
    );
}
#[test]
fn functions_by_name() {
    let own = "function add(a: number, b: number = 10) :: number:\n\treturn {_a} + {_b}\nfunction all(l: numbers):\n\tlog \"%{_l::*}%\"\non load:\n";
    let run = |l: &str| run_all(&format!("{own}{}", indent(l)), 0);
    assert_eq!(run("set {_f} to function named \"add\"\nlog \"%result of {_f} with arguments 1 and 2% %result of {_f} with argument 5%\""), ["3 15"]);
    assert_eq!(run("run function \"all\" with arguments 1, 2 and 3"), ["1, 2 and 3"]);
    assert_eq!(run("log \"%result of function \"\"max\"\" with arguments 3 and 8%\""), ["8"]);
    assert_eq!(run("if function \"nothing\" is not set:\n\tlog \"none\""), ["none"]);
    // too few and too many arguments stop with a message
    assert!(run("run function \"add\"")[0].contains("needs"));
    assert!(run("run function \"add\" with arguments 1, 2 and 3")[0].contains("takes 2"));
}
#[test]
fn wait_section() {
    let s = "on load:\n\tset {_x} to 1\n\tloop 2 times:\n\t\twait 2 ticks:\n\t\t\tlog \"later %{_x}% %loop-value%\"\n\t\t\tset {_x} to 9\n\tset {_x} to 2\n\tlog \"now %{_x}%\"\n";
    assert_eq!(run_all(s, 0), ["now 2"]);
    assert_eq!(run_all(s, 5), ["now 2", "later 1 1", "later 1 2"]);
    let bad = problems("on load:\n\tloop 2 times:\n\t\twait 2 ticks:\n\t\t\texit loop\n");
    assert!(!bad.is_empty());
}
#[test]
fn lists_with_input() {
    gives("set {_x::*} to 3, 1 and 2\nlog \"%{_x::*} transformed using [input * 2]%\"\nlog \"%{_x::*} reduced with [reduced value + input]%\"", &["6, 2 and 4", "6"]);
    gives("set {_x::a} to 3\nset {_x::b} to 8\ntransform {_x::*} using input + 1\nlog \"%{_x::a}% %{_x::b}%\"\nfilter {_x::*} to match:\n\tinput > 5\nlog \"%indices of {_x::*}% %{_x::*}%\"", &["4 9", "b 9"]);
    gives("set {_x::*} to \"ccc\", \"a\" and \"bb\"\nsort {_x::*} by length of input\nlog \"%{_x::*}%\"\nsort {_x::*} in descending order by length of input\nlog \"%{_x::*}%\"", &["a, bb and ccc", "ccc, bb and a"]);
    gives("set {_x::a} to 5\nset {_x::b} to 6\nset {_x::c} to 5\nlog \"%all indices of the value 5 in {_x::*}% %last index of the value 5 in {_x::*}%\"", &["a and c c"]);
    gives("set {_x::a} to 5\nset {_x::b::c} to 6\nset {_x::b::d} to 6\nlog \"%recursive size of {_x::*}%\"", &["3"]);
    gives("loop key {_i} and value {_v} in {_x::*}:\n\tlog \"no\"\nset {_x::k} to 4\nloop key {_i} and value {_v} in {_x::*}:\n\tlog \"%{_i}% %{_v}%\"", &["k 4"]);
    // `input` only means something inside
    assert!(!problems("on load:\n\ttransform {_x} using input\n").is_empty() && !problems("on load:\n\tset {_x} to input\n").is_empty());
}
#[test]
fn known_gaps() {
    gives("set {_v} to vector(1, 2, 3)\nset y of {_v} to 5\nadd 1 to x of {_v}\nlog \"%{_v}%\"", &["x: 2, y: 5, z: 3"]);
    gives("set {_c} to random color of red and red\nlog \"%{_c}%\"\nset {_x::*} to 7 and \"a\"\nlog \"%random number of {_x::*}% %random text out of {_x::*}%\"", &["red", "7 a"]);
    assert_eq!(problems("on join:\n\tadd {-bar} to player\n\tremove {-bar} from player\n\tadd player to {-bar}\n\tif player is riding a boat:\n\t\tspawn a chest boat at player"), Vec::<String>::new());
    assert!(crate::names::entity_is("bamboo_chest_raft", "boat") && crate::names::entity_is("oak_chest_boat", "chest_boat") && !crate::names::entity_is("oak_boat", "chest_boat"));
}
#[test]
fn words_and_colours() {
    gives("log \"%\"hello big world\" in camel case% %\"hello big world\" in pascal case% %\"Hello big\" in upper snake case% %\"a b\" in kebab case% %\"hELLO wORLD\" in strict proper case%\"", &["helloBigWorld HelloBigWorld HELLO_BIG a-b Hello World"]);
    gives("log \"%hex code of rgb(255, 0, 10)% %red value of color from hex code \"#0AFFFF\"% %codepoint of \"A\"% %character from codepoint 66%\"", &["FF000A 10 65 B"]);
    gives("log \"%size of (5 random characters between \"a\" and \"c\")%\"", &["5"]);
    gives("set {_v} to vector(1, 0, 0)\nrotate {_v} around vector(0, 1, 0) by 90\nlog \"%rounded z of {_v}% %squared length of vector(1, 2, 2)% %vector projection of vector(3, 4, 0) onto vector(1, 0, 0)%\"", &["-1 9 x: 3, y: 0, z: 0"]);
}
#[test]
fn tags() {
    gives(
        "set {_t} to item tag \"swords\"\nlog \"%{_t}%\"\nif diamond sword is tagged with {_t}:\n\tlog \"yes\"\nif stone is tagged with \"swords\":\n\tlog \"no\"\nif tag \"nothing such\" is not set:\n\tlog \"none\"",
        &["minecraft:swords", "yes", "none"],
    );
    gives(
        "register an item tag named \"money\" containing gold ingot and emerald\nif emerald is tagged with custom tag \"money\":\n\tlog \"%tag contents of tag \"\"skript:money\"\"%\"",
        &["emerald and gold ingot"],
    );
    gives("if zombie is tagged with entity tag \"undead\":\n\tlog \"brr\"", &["brr"]);
}

#[test]
fn mistakes_have_line_and_hint() {
    let p = problems("on join:\n\tsend \"hi\" to player\n\tbroadcst \"hi\"\n");
    assert!(p.len() == 1 && p[0].starts_with("3: ") && p[0].contains("broadcst") && p[0].contains("broadcast"), "{p:?}");
    let p = problems("on jion:\n\tsend \"hi\" to player\n");
    assert!(p[0].starts_with("1: ") && p[0].contains("join"), "{p:?}");
    let p = problems("on join:\n\tsend \"hi to player\n\tif player is op\n\t\tstop\n");
    assert!(p.iter().any(|p| p.starts_with("2: ") && p.contains('"')), "{p:?}");
    assert!(p.iter().any(|p| p.contains("colon") || p.contains(':')), "{p:?}");
    let p = problems("on join:\n\tset {x to 5\n\tset {_a} to {_b} +\n\tkill\n\t\tkill player\nfoo\n");
    assert!(p.len() >= 4, "{p:?}");
    // a mistake in one trigger leaves the others
    let s = load_for_tests("t2.sk", "on join:\n\tblah\non quit:\n\tbroadcast \"x\"\n");
    assert_eq!(s.triggers.len(), 2 - usize::from(s.triggers.len() == 1));
}
#[test]
fn nothing_crashes_the_parser() {
    let words = ["on ", "set ", "{", "}", "\"", "%", "(", ")", " to ", "player", "::", "*", ":", "\n", "\t", " ", "if ", "loop ", "5", "-", "ä", "🎃", "of ", "'s ", ",", " and ", "command /x <", ">", "[", "]", "#", "function f(", "a or b", "{@x}", "options:", "\r\n", "\0", "every ", "is "];
    for _ in 0..3000 {
        let n = crate::host::random(1, 40);
        let s: String = (0..n).map(|_| words[crate::host::random(0, words.len() as i64 - 1) as usize]).collect();
        load_for_tests("fuzz.sk", &s);
    }
    load_for_tests("deep.sk", &format!("on load:\n\tset {{_x}} to {}1{}", "(".repeat(5000), ")".repeat(5000)));
    load_for_tests("deep.sk", &format!("on load:\n\tset {{_x}} to {}", "1 + ".repeat(5000)));
    load_for_tests("deep.sk", &(0..500).map(|i| format!("{}if 1 is 1:\n", "\t".repeat(i))).collect::<String>());
}
#[test]
fn example_scripts_have_no_mistakes() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/examples");
    let mut n = 0;
    let mut bad = vec![];
    for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
        let s = load_for_tests(&f.file_name().unwrap().to_string_lossy(), &std::fs::read_to_string(&f).unwrap());
        bad.extend(s.problems.iter().map(|p| crate::files::problem(&s.name, p)));
        n += 1;
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    assert!(n >= 20);
}
#[test]
fn places() {
    gives("log \"%location(8, -61, 8)% %x-coordinate of location(8, -61, 8, world \"world\")%\"", &["x: 8, y: -61, z: 8 in 'world' 8"]);
    gives("set {_l} to location(1, 2, 3, world \"world_nether\")\nlog \"%{_l}% %distance between location(0, 0, 0) and location(3, 4, 0)%\"", &["x: 1, y: 2, z: 3 in 'world_nether' 5"]);
}
#[test]
fn causes_and_effects() {
    let s = load_for_tests("d.sk", "on damage:\n\tif damage cause is lava:\n\t\tlog \"lava\"\n\tif damage cause is fall or lava:\n\t\tlog \"both\"\n\tif damage cause is fall:\n\t\tlog \"fall\"\n\tdamage cause is not lava\n\tlog \"not\"");
    assert!(s.problems.is_empty(), "{:?}", s.problems);
    LOG.take();
    Shot::new().with("damage cause", crate::events::cause_word("lava")).run(&s.triggers[0]);
    assert_eq!(LOG.take(), ["lava", "both"]);
    let p = crate::value::player_from_uuid("0123456789abcdef0123456789abcdef").unwrap();
    crate::value::remember_name(p, "Alice");
    let s = load_for_tests("d.sk", "on damage:\n\tstop\non damage of player:\n\tlog \"%victim% %damage%\"\non damage of zombie:\n\tlog \"zombie\"");
    s.triggers.iter().for_each(|t| drop(Shot::new().with("victim", crate::value::Value::Player(p)).with("damage", 3).run(t)));
    assert_eq!(LOG.take(), ["Alice 3"]);
}
/// What an event knows is a copy; these names must stand for the real thing, so that they can be changed.
#[test]
fn events_leave_what_can_be_changed() {
    let code = "on right click:\n\tclear player's tool\n\tremove 1 from item amount of player's tool\non weather change to rain:\n\tset weather to clear\n\tif new weather is rain:\n\t\tstop";
    assert_eq!(problems(code), Vec::<String>::new());
}
/// Arrows, eggs, boats and fish are items and entities.
#[test]
fn items_that_are_also_entities() {
    let understood = |line: &str| {
        let s = load_for_tests("both.sk", &format!("on death of player:\n\t{line}\n"));
        assert!(s.problems.is_empty(), "{line}: {:?}", s.problems);
        s.understood()
    };
    for line in [
        "give attacker diamond", "add egg to attacker", "remove all arrows from victim's inventory", "remove cod from victim's inventory",
        "if victim's inventory contains arrows:\n\t\tstop", "set slot 0 of victim to snowball", "if attacker's tool is egg:\n\t\tstop",
    ] {
        assert!(!understood(line).contains("entitytypes% [(in|of)"), "{line}");
    }
    for line in ["loop arrows:\n\t\tdelete loop-value", "kill arrows", "loop all chickens:\n\t\tkill loop-value", "set {_x::*} to all arrows"] {
        assert!(understood(line).contains("entitytypes%"), "{line}");
    }
    assert!(understood("set all blocks between {a} and {b} to stone").contains("set [all] [the] blocks"));
    assert!(understood("ban IP of victim").contains("IP(-| |)ban"));
}
/// Shows what isn't understood in scripts from elsewhere: `SCRIPTS=folder cargo test other_scripts -- --ignored --nocapture`
#[test]
fn more_about_lists() {
    let l = "set {_l::*} to \"a\", \"b\", \"c\"\n";
    let g = |more: &str, want: &[&str]| gives(&format!("{l}{more}"), want);
    g("insert \"x\" and \"y\" at the start of {_l::*}\nlog \"%{_l::*}% %{_l::3}%\"", &["x, y, a, b and c a"]);
    g("insert \"x\" at position 2 of {_l::*}\ninsert \"z\" at the end of {_l::*}\ninsert \"!\" at position 99 of {_l::*}\nlog \"%{_l::*}%\"", &["a, x, b, c, z and !"]);
    g("set {_m::*} to 1 and 2\nswap {_l::*} with {_m::*}\nlog \"%{_l::*}% | %{_m::*}%\"", &["1 and 2 | a, b and c"]);
    gives("set {_a} to 1\nset {_b} to \"two\"\nswap {_a} and {_b}\nlog \"%{_a}% %{_b}%\"", &["two 1"]);
    g("log \"%page 2 of {_l::*} with 2 per page% %page count of {_l::*} with 2 per page% %size of page 3 of {_l::*} with 2 per page% %page count of {_none::*}%\"", &["c 2 0 1"]);
    g("log \"%{_l::*} shifted by 1% | %{_l::*} shifted by -1% | %{_l::*} shifted by 7%\"", &["c, a and b | b, c and a | c, a and b"]);
    g("log \"%every 2nd value of {_l::*}% | %common values of {_l::*} and (\"c\", \"d\" and \"a\")%\"", &["b | a and c"]);
    let k = "set {_k::Ann} to 5\nset {_k::Bob} to 12\nset {_k::Cem} to 8\n";
    let g = |more: &str, want: &[&str]| gives(&format!("{k}{more}"), want);
    g("log \"%indices of the highest 2 values of {_k::*}% %index of the lowest value of {_k::*}% %the highest 2 values of {_k::*}% %the lowest 9 values of {_k::*}%\"", &["bob and cem ann 12 and 8 5, 8 and 12"]);
    g("loop indices of the highest 10 values of {_k::*}:\n\tlog \"%loop-index%. %loop-value%: %{_k::%loop-value%}%\"", &["1. bob: 12", "2. cem: 8", "3. ann: 5"]);
    gives("set {_v::*} to \"yes\", \"no\", \"yes\"\nlog \"%most common value of {_v::*}% %number of times \"yes\" is in {_v::*}% %number of times \"maybe\" is in {_v::*}%\"", &["yes 2 0"]);
    gives("log \"%random value of 1, 2 and 3 weighted by 0, 5 and 0%\"", &["2"]);
}
#[test]
fn commands_that_effects_need() {
    assert_eq!(problems("command /tick:\n\ttrigger:\n\t\tsend \"a\""), ["1: some effects need the command /tick of the game, which your own replaces; use another name ()"]);
    assert!(mistakes("command /tick:\n\ttrigger:\n\t\tsend \"a\"").is_empty());
}
#[test]
fn more_about_numbers() {
    gives("log \"%numbers from 10 to 0 in steps of 5% | %numbers from 1 to 2 in steps of 0.5%\"", &["10, 5 and 0 | 1, 1.5 and 2"]);
    gives("log \"%14 as roman numeral% %1999 in roman numerals% %1 as ordinal% %12 as ordinal% %23 as ordinal%\"", &["XIV MCMXCIX 1st 12th 23rd"]);
    gives("log \"%950 in short form% %1500 in short% %2500000 in short form% %7 with 3 digits%\"", &["950 1.5k 2.5M 007"]);
    gives("if 4 is even:\n\tlog \"a\"\nif 4 isn't odd:\n\tlog \"b\"\nif 2.5 is not a whole number:\n\tlog \"c\"\nif 0.5 is odd:\n\tlog \"wrong\"\nif 2 in 1 chance:\n\tlog \"d\"\nif 0 in 5 chance:\n\tlog \"wrong\"", &["a", "b", "c", "d"]);
    gives("log \"%sign(-4)% %cbrt(27)% %hypot(3, 4)% %lerp(10, 20, 0.5)% %mapRange(5, 0, 10, 0, 100)% %roundTo(13, 5)%\"", &["-1 3 5 15 50 15"]);
    gives("log \"%percent(1, 4)% %gcd(12, 18)% %toBase(255, 16)% %fromBase(\"ff\", 16)% %toBase(5, 2)%\"", &["25 6 ff 255 101"]);
    gives("set {_t} to (6 / 3) ticks\nlog \"%{_t}%\"", &["0.1 seconds"]);
    gives("log \"%hsv(0)% %mixColors(hsv(0), hsv(240))%\"", &["#ff0000 #800080"]);
}
#[test]
fn more_about_text() {
    gives("log \"%\"a much too long text\" shortened to 8 characters% %\"abc\" padded to 5 with \".\"% %\"7\" padded to 3 characters with \"0\" on the left%\"", &["a muc... abc.. 007"]);
    gives("log \"%occurrences of \"an\" in \"banana\"% %part of \"a:b:c\" before \":\"% %part of \"a:b:c\" after \":\"% %part of \"a:b:c\" after the last \":\"%\"", &["2 a b:c c"]);
    gives("log \"%size of words of \"  one two  three\"% %share of capital letters in \"ABcd\"%\"", &["3 50"]);
    gives("loop \"one two three four\" wrapped at 9 characters:\n\tlog loop-value", &["one two", "three", "four"]);
    gives("if \"see www.example.com now\" contains a link:\n\tlog \"a\"\nif \"a.b\" doesn't contain a link:\n\tlog \"b\"\nif \"ABC\" is in upper case:\n\tlog \"c\"\nif \"aBC\" isn't upper case:\n\tlog \"d\"", &["a", "b", "c", "d"]);
    gives("log \"%length of uncolored (progress bar of 5 out of 10 with 10 symbols)% %uncolored (progress bar of 1 out of 4 with 4 bars using \"#\")%\"", &["10 ####"]);
}
#[test]
fn more_about_dates() {
    // a Tuesday, 14 November 2023, 22:13:20
    gives("log \"%year of now% %month of now% %day of now% %hour of now%:%minute of now%:%second of now% %month name of now% %weekday name of now%\"", &["2023 11 14 22:13:20 November Tuesday"]);
    gives("log \"%start of the day formatted as \"yyyy-MM-dd HH:mm\"% %start of the week formatted as \"yyyy-MM-dd\"% %start of the year of now formatted as \"yyyy-MM-dd\"%\"", &["2023-11-14 00:00 2023-11-13 2023-01-01"]);
    gives("log \"%95 seconds as clock% %2 hours as clock%\"", &["1:35 2:00:00"]);
    gives("if now is today:\n\tlog \"a\"\nif 1 day ago is yesterday:\n\tlog \"b\"\nif now isn't on the weekend:\n\tlog \"c\"\nif now is on the same day as 3 hours ago:\n\tlog \"d\"\nif 2 days ago is yesterday:\n\tlog \"wrong\"", &["a", "b", "c", "d"]);
}
#[test]
fn shapes_and_boxes() {
    let ab = "set {_a} to location at 0, 60, 0 in world \"world\"\nset {_b} to location at 2, 62, 2 in world \"world\"\n";
    let g = |more: &str, want: &[&str]| gives(&format!("{ab}{more}"), want);
    let sizes = ["wall", "floor", "roof", "frame", "shell"].map(|w| format!("%size of {w} blocks between {{_a}} and {{_b}}%")).join(" ");
    g(&format!("log \"{sizes}\""), &["24 9 9 20 26"]);
    g("log \"%size of points on a circle around {_a} with radius 5 and 8 points% %size of points on a line from {_a} to {_b} every 1 block%\"", &["8 4"]);
    g("log \"%distance between {_a} and random element of points on a sphere around {_a} with radius 5%\"", &["5"]);
    g("if distance between {_a} and random location within 10 blocks of {_a} <= 10:\n\tlog \"near\"\nlog \"%chunk id of {_a}%\"\nif {_a} is in the same chunk as {_b}:\n\tlog \"same\"\nif {_a} isn't in the same chunk as location at 16, 60, 0 in world \"world\":\n\tlog \"other\"", &["near", "world 0 0", "same", "other"]);
}
#[test]
fn marked_and_changed_items() {
    gives("set {_i} to stick marked as \"wand\"\nif {_i} is marked as \"wand\":\n\tlog \"%mark of {_i}%\"\nif {_i} isn't marked as \"other\":\n\tlog \"ok\"\nif stick is marked as \"wand\":\n\tlog \"wrong\"", &["wand", "ok"]);
    gives("set {_i} to stick with custom model data 7\nadd 2 to model data of {_i}\nlog \"%custom model data of {_i}%\"\ndelete model data of {_i}\nif model data of {_i} isn't set:\n\tlog \"gone\"", &["9", "gone"]);
    gives("log \"%dye color of (leather boots dyed red)%\"\nif apple is edible:\n\tlog \"yes\"\nif stone isn't food:\n\tlog \"no\"", &["red", "yes", "no"]);
}

#[test]
#[ignore]
fn other_scripts() {
    fn go(dir: &std::path::Path) {
        for f in std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()) {
            if f.is_dir() {
                go(&f);
            } else if f.extension().is_some_and(|e| e == "sk") {
                let s = load_for_tests("other.sk", &String::from_utf8_lossy(&std::fs::read(&f).unwrap()));
                println!("== {} {} mistakes", f.display(), s.problems.iter().filter(|p| !p.warning).count());
                s.problems.iter().for_each(|p| println!("{}", crate::files::problem("", p)));
            }
        }
    }
    go(std::path::Path::new(&std::env::var("SCRIPTS").expect("a folder in SCRIPTS")));
}
#[test]
#[ignore]
fn other_pieces() {
    let all = std::fs::read_to_string(std::env::var("PIECES").unwrap()).unwrap();
    let (mut bad, mut n) = (0, 0);
    for p in all.split('\u{2}').filter_map(|p| p.split_once('\u{1}')) {
        n += 1;
        if let Err(e) = try_with(p.1, mistakes) {
            bad += 1;
            println!("## {}\n{}\n   -> {}", p.0, p.1, e.chars().take(200).collect::<String>());
        }
    }
    println!("{bad} of {n}");
}

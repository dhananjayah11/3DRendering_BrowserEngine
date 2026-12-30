use nexus_network::{file_key, NetworkMap};
use serde_json::{json, Value};

// Uids have the server's form: the fifth part is the structure window (PRODUCT or PROCESS here).
fn product(id: &str) -> String { format!("SR::N::BOMLine..2.{id}.CC.PRODUCT.occ.1...") }
fn process(id: &str) -> String { format!("SR::N::Mfg0BvrOperation..2.{id}.CC.PROCESS.occ.1...") }
fn ticket(file: &str) -> String { format!("{}Tf7%3b%5cvol%5c{file}.jt", "ab12".repeat(16)) }
fn key(file: &str) -> String { format!("%5cvol%5c{file}.jt") }

fn line(uid: &str, parent: &str, name: &str, revision: &str) -> Value {
    json!({ uid: { "uid": uid, "props": {
        "bl_parent": { "dbValues": [parent], "uiValues": ["7f"] },
        "bl_line_name": { "dbValues": [name], "uiValues": [name] },
        "bl_revision": { "dbValues": [revision], "uiValues": [name] } } } })
}
fn response(lines: &[Value]) -> Value {
    let all: serde_json::Map<_, _> = lines.iter().flat_map(|l| l.as_object().unwrap().clone()).collect();
    json!({ "ServiceData": { "modelObjects": all } })
}
fn files(entries: &[(&str, &str)]) -> Value {
    let all: serde_json::Map<_, _> = entries.iter()
        .map(|(uid, f)| ((*uid).to_owned(), json!({ "additionalPropertiesMap2": { "JTFileTicket": [ticket(f)] } }))).collect();
    json!({ "relatedObjectsMap": all })
}
fn change(owner: &str, relation: &str, kind: &str, uid: &str) -> [Value; 2] {
    let id = format!("{owner}{kind}");
    [json!({ "eventId": format!("{id}m"), "eventType": "modifyRelations", "eventObjectUid": owner, "eventData": [relation], "relatedEvents": [id] }),
     json!({ "eventId": id, "eventType": kind, "eventObjectUid": uid, "eventData": [] })]
}
fn save(events: &[[Value; 2]]) -> Value { json!({ "saveEvents": events.concat() }) }

/// Product: car > (engine > piston, body). Process: op1, op2.
fn car() -> NetworkMap {
    let mut map = NetworkMap::default();
    let p = product;
    map.learn(&response(&[
        line(&p("car"), "", "Car", "rCar"), line(&p("engine"), &p("car"), "Engine", "rEngine"),
        line(&p("piston"), &p("engine"), "Piston", "rPiston"), line(&p("body"), &p("car"), "Body", "rBody"),
        line(&process("op1"), "", "Op 1", "rOp1"), line(&process("op2"), "", "Op 2", "rOp2"),
    ]));
    map.learn(&files(&[(&p("piston"), "piston"), (&p("body"), "body")]));
    map
}
fn under(map: &mut NetworkMap, uid: String) -> Vec<String> { let mut f = map.files_under(&[uid]); f.sort(); f }

#[test]
fn children_are_known_without_another_request() {
    let mut map = car();
    assert_eq!(under(&mut map, product("engine")), [key("piston")]);
    map.set_visible(&[product("engine")], false);
    assert_eq!(map.hidden_files(), [key("piston")]);
    map.set_visible(&[product("engine")], true);
    assert!(map.hidden_files().is_empty());
}

#[test]
fn moved_part_follows_its_new_assembly() {
    let mut map = car();
    assert!(map.learn(&response(&[line(&product("piston"), &product("body"), "Piston", "rPiston")])));
    assert!(under(&mut map, product("engine")).is_empty());
    map.set_visible(&[product("engine")], false);
    assert!(map.hidden_files().is_empty(), "the old assembly no longer controls it");
    map.set_visible(&[product("body")], false);
    assert_eq!(map.hidden_files(), [key("body"), key("piston")]);
}

#[test]
fn consumed_part_stays_in_the_product_and_joins_the_operation() {
    let mut map = car();
    let used = process("used");
    let mut saved = save(&[change(&process("op1"), "Mfg0consumed_material", "addedToRelation", &used)]);
    saved["ServiceData"] = response(&[line(&used, &process("op1"), "Piston", "rPiston")])["ServiceData"].clone();
    map.learn(&saved);
    assert_eq!(under(&mut map, process("op1")), [key("piston")], "the file is found through the shared revision");
    assert_eq!(under(&mut map, product("engine")), [key("piston")]);
    assert_eq!(map.lines_of(&key("piston")).len(), 2);

    map.set_visible(&[process("op1")], false);
    assert_eq!(map.hidden_files(), [key("piston")], "the product line follows the operation's eye");

    map.learn(&save(&[change(&process("op1"), "Mfg0consumed_material", "removedFromRelation", &used),
        change(&process("op2"), "Mfg0consumed_material", "addedToRelation", &used)]));
    assert!(under(&mut map, process("op1")).is_empty());
    assert_eq!(under(&mut map, process("op2")), [key("piston")]);
    map.learn(&save(&[change(&process("op2"), "Mfg0consumed_material", "removedFromRelation", &used)]));
    assert!(under(&mut map, process("op2")).is_empty());
    assert_eq!(map.lines_of(&key("piston")), [product("piston")]);
}

#[test]
fn save_event_naming_the_product_line_does_not_move_it() {
    let mut map = car();
    map.learn(&save(&[change(&process("op1"), "Mfg0consumed_material", "addedToRelation", &product("piston"))]));
    assert_eq!(map.parent_of(&product("piston")), Some(product("engine").as_str()));
    assert_eq!(under(&mut map, process("op1")), [key("piston")]);
}

#[test]
fn removed_part_is_no_longer_drawn_and_can_come_back() {
    let mut map = car();
    map.learn(&json!({ "ServiceData": { "deleted": [product("engine")] } }));
    assert_eq!(map.hidden_files(), [key("piston")]);
    map.learn(&files(&[(&product("piston"), "piston")]));
    assert!(map.hidden_files().is_empty());
}

#[test]
fn new_lines_follow_what_is_already_hidden() {
    let mut map = car();
    map.set_visible(&[product("engine")], false);
    map.learn(&json!({ "extraObjs": [{ "parentInfo": { "bomLine": { "uid": product("engine") } }, "childrenInfo": [
        { "bomLine": { "uid": product("ring") }, "relatedObjects": [{ "namedRefList": [{ "fileTicket": ticket("ring") }] }] }] }] }));
    assert_eq!(map.hidden_files(), [key("piston"), key("ring")]);
    map.learn(&response(&[line(&process("used"), &process("op1"), "Piston", "rPiston")]));
    assert_eq!(map.hidden_files(), [key("piston"), key("ring")], "consuming a hidden part does not bring it back");
}

#[test]
fn trees_are_linked_by_the_servers_own_composites() {
    let mut map = car();
    map.learn(&json!({ "relatedObjectsMap": { product("piston"): { "additionalPropertiesMap2": { "composites": [process("used")] } } } }));
    assert_eq!(map.lines_of(&key("piston")), [product("piston"), process("used")]);
}

#[test]
fn a_file_shared_by_lines_of_one_assembly_only() {
    let mut map = car();
    map.learn(&files(&[(&product("car"), "names"), (&process("op1"), "names")]));
    map.mark_shapeless(&key("names"));
    map.set_visible(&[process("op1")], false);
    assert!(map.hidden_files().is_empty(), "a file without shapes does not link lines");
}

#[test]
fn a_loop_in_the_data_ends() {
    let mut map = car();
    map.learn(&response(&[line(&product("car"), &product("piston"), "Car", "rCar")]));
    assert_eq!(map.subtree(&product("car")).len(), 4);
}

#[test]
fn tickets_become_stable_keys() {
    assert_eq!(file_key(&ticket("a")), Some(key("a").as_str()));
    assert_eq!(file_key("not-a-ticket.jt"), None);
    assert_eq!(file_key(&format!("{}\\vol\\a.JT", "0f".repeat(16))), Some("\\vol\\a.JT"));
    assert_eq!(file_key(&format!("{}secret.jt", "0f".repeat(16))), None);
}
#[test]
fn assembly_taken_out_and_added_back_later_keeps_its_parts() {
    let mut map = car();
    let relation = "Mfg0sub_elements";
    map.learn(&json!({ "ServiceData": { "deleted": [product("piston")] } }));
    map.learn(&files(&[(&product("valve"), "valve")]));
    map.learn(&response(&[line(&product("valve"), &product("engine"), "Valve", "rValve")]));
    map.learn(&save(&[change(&product("car"), relation, "removedFromRelation", &product("engine"))]));
    assert_eq!(map.hidden_files(), [key("piston"), key("valve")]);

    map.set_visible(&[product("body")], false);
    map.learn(&save(&[change(&product("body"), relation, "addedToRelation", &product("engine"))]));
    assert_eq!(under(&mut map, product("body")), [key("body"), key("valve")], "a part deleted on its own stays deleted");
    assert!(map.hidden_files().contains(&key("valve")), "it follows its new, hidden assembly");
    map.set_visible(&[product("body")], true);
    assert_eq!(map.hidden_files(), [key("piston")]);
}

#[test]
fn restored_hidden_assembly_follows_its_visible_parent() {
    let mut map = car();
    let relation = "Mfg0sub_elements";
    map.set_visible(&[product("engine")], false);
    map.learn(&save(&[change(&product("car"), relation, "removedFromRelation", &product("engine"))]));
    map.learn(&save(&[change(&product("car"), relation, "addedToRelation", &product("engine"))]));
    assert!(map.hidden_files().is_empty());
}

use crate::{engine::*, geometry::*};
use serde_json::{Value, json};
use std::{collections::HashSet, fs, path::PathBuf};
fn sandbox() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "CraftShelf-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&p).unwrap();
    p
}
#[test]
fn security() {
    assert!(!valid("../../evil"));
    assert!(!valid("00000000-0000-0000-0000-00000000000/"));
    assert_eq!(clean("../../x:\\bad\n").contains('.'), false);
    assert!(
        glb(
            &json!({"body":{"positions":[1,0,0],"indices":[0,2,1]}}),
            "x"
        )
        .is_none()
    );
    assert!(
        dxf(
            &json!({"plan":{"entities":[{"type":"circle","x":"0\nENDSEC","y":0,"r":2}]}}),
            "x"
        )
        .is_none()
    );
}
#[test]
fn batch() {
    let p = sandbox();
    let out = p.join("out");
    let src = p.join("src");
    for i in 0..181 {
        let d = src.join(i.to_string());
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("item.json"),json!({"name":format!("chair{i}"),"format":"cadcraft-library-item","category":"casework","body":{"type":"box","x":0,"y":0,"z":0,"w":400,"d":650,"h":900}}).to_string()).unwrap()
    }
    let state: Shared = Default::default();
    run(Job::Local, src.clone(), out.clone(), state.clone()).unwrap();
    assert_eq!(state.lock().unwrap().made, 181);
    assert_eq!(
        fs::read_dir(out.join("Group-casework/Batch-0001"))
            .unwrap()
            .count(),
        180
    );
    let s: Shared = Default::default();
    run(Job::Local, src, out, s.clone()).unwrap();
    assert_eq!(s.lock().unwrap().kept, 181);
    fs::remove_dir_all(p).unwrap();
}
#[test]
fn plan() {
    let data = dxf(
        &json!({"plan":{"entities":[{"type":"circle","x":0,"y":0,"r":5}]}}),
        "part",
    )
    .unwrap();
    assert!(String::from_utf8(data).unwrap().contains("CIRCLE"))
}
#[test]
#[ignore]
fn live() {
    let s: Shared = Default::default();
    let root: Value = serde_json::from_slice(
        &get(
            &agent(),
            &format!("{API}?page=1&per=100&openings=1&kind=all"),
            &s,
        )
        .unwrap(),
    )
    .unwrap();
    let x = &root["data"]["items"][0];
    println!("Total {} first {}", root["data"]["total"], x["name"]);
    let p = sandbox();
    fs::write(p.join("CraftShelf-index.json"), json!([x]).to_string()).unwrap();
    run(
        Job::Download(HashSet::from([x["category"].as_str().unwrap().into()])),
        p.clone(),
        p.join("out"),
        s.clone(),
    )
    .unwrap();
    for f in fs::read_dir(p.join("out")).unwrap().flatten() {
        if f.path().is_file() {
            println!("{}", fs::read_to_string(f.path()).unwrap())
        }
    }
    assert_eq!(s.lock().unwrap().made, 1)
}

#[test]
#[ignore]
fn benchmark() {
    if let Some(path) = std::env::var_os("CRAFTSHELF_TEST_INPUT") {
        let s: Shared = Default::default();
        let now = std::time::Instant::now();
        run(
            Job::Local,
            path.into(),
            PathBuf::from("sample-out"),
            s.clone(),
        )
        .unwrap();
        println!("{} created in {:?}", s.lock().unwrap().made, now.elapsed());
    }
}

use std::{fs, path::Path};
fn s(p: &gm8exe::asset::PascalString) -> String { String::from_utf8_lossy(&p.0).replace("\r\n", "\n").replace('\r', "\n") }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let file = fs::read(&a[1]).unwrap(); let out = Path::new(&a[2]);
    let g = gm8exe::reader::from_exe(file, None::<fn(&str)>, false, true).map_err(|e| e.to_string()).unwrap();
    for d in ["scripts", "objects", "rooms"] { fs::create_dir_all(out.join(d)).unwrap(); }
    for x in g.scripts.iter().flatten() { fs::write(out.join("scripts").join(s(&x.name) + ".gml"), s(&x.source)).unwrap(); }
    for x in g.objects.iter().flatten() {
        let mut t = format!("// sprite {} parent {} depth {} persistent {}\n", x.sprite_index, x.parent_index, x.depth, x.persistent);
        for (i, l) in x.events.iter().enumerate() { for (n, acts) in l {
            t += &format!("\n#event {} {}\n", i, n);
            for c in acts { t += &format!("[lib {} id {} kind {} exec {} fn {}] {}\n", c.lib_id, c.id, c.action_kind, c.execution_type, s(&c.fn_name), c.param_strings[..c.param_count.min(8)].iter().map(s).collect::<Vec<_>>().join(" | ")); }
        } }
        fs::write(out.join("objects").join(s(&x.name) + ".txt"), t).unwrap();
    }
    for x in g.rooms.iter().flatten() {
        let mut t = format!("{}x{} speed {} inst {} tiles {}\n{}\n", x.width, x.height, x.speed, x.instances.len(), x.tiles.len(), s(&x.creation_code));
        for i in x.instances.iter().filter(|i| !i.creation_code.0.is_empty()) { t += &format!("inst {} obj {}: {}\n", i.id, i.object, s(&i.creation_code)); }
        fs::write(out.join("rooms").join(s(&x.name) + ".txt"), t).unwrap();
    }
    println!("sprites {} bg {} sounds {} scripts {} objects {} rooms {} ext {:?}", g.sprites.iter().flatten().count(), g.backgrounds.iter().flatten().count(), g.sounds.iter().flatten().count(), g.scripts.iter().flatten().count(), g.objects.iter().flatten().count(), g.rooms.iter().flatten().count(), g.extensions.iter().map(|e| s(&e.name)).collect::<Vec<_>>());
}

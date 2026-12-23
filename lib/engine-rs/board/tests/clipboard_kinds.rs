//! 号码 链接 地址 told on made-up entries (data/clipboard_kinds*.tsv: the kinds, the text, why it is hard).

use youmo_board::clipboard_kinds::kinds;

const WORKED_ON: &str = include_str!("data/clipboard_kinds.tsv");

/// Of a kind: told and right, told, should be told.
type Counts = [[u32; 3]; 3];

fn counted(set: &str, show: bool) -> Counts {
    let mut counts = Counts::default();
    for line in set.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let (kind, why) = (fields[0], fields[fields.len() - 1]);
        let text = fields[1..fields.len() - 1].join("\t").replace("\\n", "\n").replace("\\t", "\t");
        let k = kinds(&text.encode_utf16().collect::<Vec<_>>());
        for (i, (name, told)) in [('N', k.number), ('L', k.link), ('A', k.address)].into_iter().enumerate() {
            let should = kind.contains(name);
            counts[i][0] += u32::from(told && should);
            counts[i][1] += u32::from(told);
            counts[i][2] += u32::from(should);
            if show && told != should {
                println!("{} {name} {text:?} ({why})", if told { "wrong " } else { "missed" });
            }
        }
    }
    counts
}

#[test]
fn worked_on() {
    println!("{:?}", counted(WORKED_ON, true));
}

#[test]
#[ignore]
fn tmp_corpus() {
    for p in std::env::var("CORPUS").unwrap().split(':') {
        let s = String::from_utf8_lossy(&std::fs::read(p).unwrap()).into_owned();
        let (mut n, mut c) = (0, [0; 3]);
        for l in s.lines().flat_map(|l| l.split('\t')) {
            n += 1;
            let k = kinds(&l.encode_utf16().collect::<Vec<_>>());
            for (i, t) in [k.number, k.link, k.address].into_iter().enumerate() {
                c[i] += u32::from(t);
                if t { println!("{} {}", ["N", "L", "A"][i], l.chars().take(1900).collect::<String>()); }
            }
        }
        println!("== {p} {n} {c:?}");
    }
}
#[test]
#[ignore]
fn tmp_dbg() {
    for l in std::fs::read_to_string("../../../docs/keyboard.md").unwrap().lines() {
        if !(l.contains("粤州") || l.contains("3+3=6")) { continue; }
        let v: Vec<char> = l.chars().collect();
        // shortest failing piece
        let t = |s: &[char]| { let k = kinds(&s.iter().collect::<String>().encode_utf16().collect::<Vec<_>>()); k.number || k.address };
        if let Some((a, b)) = (1..60).flat_map(|n| (0..v.len().saturating_sub(n)).map(move |a| (a, a + n))).find(|&(a, b)| t(&v[a..b])) {
            println!("DBG {}", v[a..b].iter().collect::<String>());
        }
    }
}

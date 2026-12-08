//! 网址和邮箱 as Kotlin's ime-core has them (parity/panels/, written by ime-eval's AddressParityTest).

mod keys;

use keys::{or_null, said, same};
use youmo_board::address_book::{self, AddressBook, AddressField, AddressLists};
use youmo_board::address_learning::{AddressLearning, Left, Read};
use youmo_board::address_suggestions::suggest;

fn field(name: &str) -> Option<AddressField> {
    match name {
        "EMAIL" => Some(AddressField::Email),
        "URL" => Some(AddressField::Url),
        _ => None,
    }
}

fn lists() -> [AddressLists; 2] {
    let own = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
    let url = own(&[".com", ".中国", ".ıo", ".cn", ".x.cn", ".com.cn", ".co"]);
    [AddressLists::default(), AddressLists { email: own(&["qq.com", "x.y", "例子.中国", "ıx.y"]), url }]
}

#[test]
fn lists_as_kotlin() {
    same("panels/address-lists", |f| {
        let lists = AddressLists::parse(f[0], f[1]);
        said![lists.email.join(" "), lists.url.join(" "), address_book::is_address(f[0])]
    });
}

#[test]
fn book_as_kotlin() {
    let lists = lists();
    let mut book = AddressBook::default();
    same("panels/address-book", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        match op[0] {
            "read" => book = AddressBook::parse(f[1], f[2]),
            "merge" => book.merge(&AddressBook::parse(f[1], f[2])),
            "forget" => book.forget(op[1]),
            "clear" => book.forget_addresses(),
            _ => {
                let n: usize = op[2].parse().unwrap();
                book.left(field(op[1]).unwrap(), op[3], &lists[n / 2], n % 2 == 1, op[4]);
            }
        }
        said![book.serialize_counts(), book.serialize_addresses(), book.count("@qq.com")]
    });
    same("panels/address-limits", |f| {
        let (n, step): (usize, usize) = (f[0].parse().unwrap(), f[1].parse().unwrap());
        let [counts, addresses] = ["k", "a@b.c"]
            .map(|name| (1..=n).map(|i| format!("{}\t{name}{i}", i * step % 11 + 1)).collect::<Vec<_>>().join("\n"));
        let all = AddressBook::parse(&counts, &addresses);
        let [mut merged, mut kept] = [all.clone(), all.clone()];
        merged.merge(&AddressBook::parse("", &addresses.replace("a@", "b@")));
        kept.left(AddressField::Email, "new@qq.com", &lists[0], true, "");
        let books = [all, merged, kept].into_iter().flat_map(|b| [b.serialize_counts(), b.serialize_addresses()]);
        let long =
            [253, 254, 255].map(|n| address_book::is_address(&format!("{}@qq.co", "a".repeat(n - 6))).to_string());
        books.chain(long).collect()
    });
}

#[test]
fn suggestions_as_kotlin() {
    let lists = lists();
    same("panels/address-suggest", |f| {
        let n: usize = f[3].parse().unwrap();
        let book = (n != 2).then(|| AddressBook::parse(f[5], f[6]));
        let all = suggest(field(f[0]).unwrap(), f[1], f[2], &lists[n % 2], book.as_ref(), f[4].parse().unwrap());
        if all.is_empty() {
            return said!["none"];
        }
        all.iter()
            .map(|s| format!("{} {} {} {} {}", s.shown, s.text, s.cursor, s.delete_before, s.delete_after))
            .collect()
    });
}

#[test]
fn learning_as_kotlin() {
    let mut learning = AddressLearning::default();
    let told = |left: Option<Left>| {
        or_null(left.map(|l| format!("{} {} {}", format!("{:?}", l.field).to_uppercase(), l.text, l.started)))
    };
    same("panels/address-learning", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let read = match *op.last().unwrap() {
            "unread" => Read::Nothing,
            "long" => Read::TooLong,
            text => Read::Text(text.into()),
        };
        let mut left = None;
        match op[0] {
            "new" => learning = AddressLearning::default(),
            "start" => left = learning.start(op[1], field(op[2]), read, op[3].parse().unwrap()),
            "end" => left = learning.end(op[1].parse().unwrap()),
            _ => learning.seen(read),
        }
        said![told(left), told(learning.left())]
    });
}

//! LS-EVID-3: QMP's reader gives the same messages for a stream however it is cut (T62).

use proptest::prelude::*;
use twin_core::qmp_wire::{Message, Reader};

const STREAM: &[u8] = b"{\"QMP\":{\"version\":{\"qemu\":{\"micro\":4,\"minor\":1,\"major\":11},\"package\":\"\"},\"capabilities\":[]}}\r\n\
{\"return\":{},\"id\":1}\r\n\
{\"timestamp\":{\"seconds\":1,\"microseconds\":2},\"event\":\"RESUME\"}\r\n\
not json\r\n\
{\"error\":{\"class\":\"GenericError\",\"desc\":\"Device 'vnc' not found\"},\"id\":2}\r\n\
\r\n\
{\"return\":\"\",\"id\":3}\n\
{\"event\":\"SHUTDOWN\",\"data\":{\"guest\":true,\"reason\":\"guest-shutdown\"}}\r\n";

fn read(cuts: &[usize]) -> Vec<Result<Message, String>> {
    let mut edges: Vec<usize> = cuts.iter().map(|c| c % (STREAM.len() + 1)).collect();
    edges.push(STREAM.len());
    edges.sort_unstable();
    let (mut r, mut out, mut from) = (Reader::default(), Vec::new(), 0);
    for to in edges {
        r.push(&STREAM[from..to]);
        from = to;
        out.extend(r.by_ref().map(|m| m.map_err(|e| e.message)));
    }
    out
}

proptest! {
    #[test]
    fn a_stream_cut_anywhere_reads_the_same(cuts in prop::collection::vec(0usize..400, 0..12)) {
        let whole = read(&[]);
        prop_assert_eq!(whole.len(), 7);
        prop_assert_eq!(read(&cuts), whole);
    }
}

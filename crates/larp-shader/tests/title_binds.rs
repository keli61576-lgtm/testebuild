//! Real title programs (Series X 1.0.2.1), whose host binds must stay in the
//! conventions `larp-gpu`'s root signatures are built from: descriptor tables
//! and unpacked user data only (no `space4` static views, no promoted flat
//! tables, no packed user data — the host does not implement those yet).

use larp_shader::emit;

#[test]
fn title_programs_bind_through_tables_and_unpacked_user_data() {
    for (name, bytes) in [
        (
            "compute",
            &include_bytes!("title/00167d58cc5a78d7.compute.cdxil")[..],
        ),
        (
            "vertex",
            &include_bytes!("title/a21f8bfb292856a1.vertex.cdxil")[..],
        ),
        (
            "pixel",
            &include_bytes!("title/8e67a3f9884f457d.pixel.cdxil")[..],
        ),
    ] {
        let h = emit::translate(bytes).expect("the title program translates");
        assert!(h.static_views.is_empty(), "{name}: static views promoted");
        assert!(h.promo_cbvs.is_empty(), "{name}: promo CBVs promoted");
        assert!(h.flat_tables.is_empty(), "{name}: flat tables promoted");
        assert!(
            h.user_data.iter().all(|u| u.index == u.sparse),
            "{name}: user data packed"
        );
    }
}

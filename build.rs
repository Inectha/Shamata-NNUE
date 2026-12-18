use std::env;
use std::fs;
use std::path::PathBuf;

/// Embeds `assets/shamata.ico` as the default Windows application icon (`RT_GROUP_ICON` #1)
/// directly into a COFF `.rsrc` object file, without requiring external `windres` or `rc.exe`.
fn main() {
    println!("cargo:rerun-if-changed=assets/shamata.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let (machine, reloc_type): (u16, u16) = match arch.as_str() {
        "x86_64" => (0x8664, 0x0003), // IMAGE_FILE_MACHINE_AMD64, IMAGE_REL_AMD64_ADDR32NB
        "x86" => (0x014c, 0x0007),    // IMAGE_FILE_MACHINE_I386, IMAGE_REL_I386_DIR32NB
        "aarch64" => (0xAA64, 0x0002), // IMAGE_FILE_MACHINE_ARM64, IMAGE_REL_ARM64_ADDR32NB
        _ => return,
    };

    let ico = fs::read("assets/shamata.ico").expect("Failed to read assets/shamata.ico");
    let obj = build_icon_coff(&ico, machine, reloc_type);

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let obj_path = out_dir.join("shamata_icon.o");
    fs::write(&obj_path, obj).expect("Failed to write shamata_icon.o");

    println!("cargo:rustc-link-arg-bins={}", obj_path.display());
}

fn build_icon_coff(ico: &[u8], machine: u16, reloc_type: u16) -> Vec<u8> {
    assert!(ico.len() >= 6, "Invalid ICO header");
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    assert!(
        count > 0 && ico.len() >= 6 + count * 16,
        "Invalid ICO directory"
    );

    // Extract individual icon images and build RT_GROUP_ICON payload.
    let mut images: Vec<&[u8]> = Vec::with_capacity(count);
    let mut group_data = Vec::with_capacity(6 + count * 14);
    group_data.extend_from_slice(&0u16.to_le_bytes()); // Reserved
    group_data.extend_from_slice(&1u16.to_le_bytes()); // Type = 1 (Icon)
    group_data.extend_from_slice(&(count as u16).to_le_bytes());

    for i in 0..count {
        let entry = &ico[6 + i * 16..6 + (i + 1) * 16];
        let size = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        images.push(&ico[offset..offset + size]);

        group_data.extend_from_slice(&entry[0..12]);
        group_data.extend_from_slice(&((i + 1) as u16).to_le_bytes()); // nID
    }

    // Resource tree layout inside `.rsrc`:
    // 1. Root directory (2 entries: RT_ICON=3, RT_GROUP_ICON=14)
    // 2. RT_ICON type dir (count entries: IDs 1..=count)
    // 3. RT_GROUP_ICON type dir (1 entry: ID 1)
    // 4. count + 1 language dirs (1 entry each: Lang 0x0409)
    // 5. count + 1 IMAGE_RESOURCE_DATA_ENTRY structs (16 bytes each)
    // 6. Aligned resource data blobs (images[0..count], then group_data)
    let root_off = 0usize;
    let root_size = 16 + 2 * 8;

    let icon_type_dir_off = root_off + root_size;
    let icon_type_dir_size = 16 + count * 8;

    let group_type_dir_off = icon_type_dir_off + icon_type_dir_size;
    let group_type_dir_size = 16 + 8;

    let lang_dirs_off = group_type_dir_off + group_type_dir_size;
    let lang_dir_size = 16 + 8;
    let total_resources = count + 1;

    let data_entries_off = lang_dirs_off + total_resources * lang_dir_size;
    let blobs_off = data_entries_off + total_resources * 16;

    let mut rsrc = vec![0u8; blobs_off];
    let mut reloc_offsets = Vec::with_capacity(total_resources);

    // Root dir
    write_dir_header(&mut rsrc, root_off, 2);
    write_dir_entry(
        &mut rsrc,
        root_off + 16,
        3,
        0x8000_0000 | icon_type_dir_off as u32,
    );
    write_dir_entry(
        &mut rsrc,
        root_off + 24,
        14,
        0x8000_0000 | group_type_dir_off as u32,
    );

    // RT_ICON type dir
    write_dir_header(&mut rsrc, icon_type_dir_off, count as u16);
    for i in 0..count {
        let lang_off = lang_dirs_off + i * lang_dir_size;
        write_dir_entry(
            &mut rsrc,
            icon_type_dir_off + 16 + i * 8,
            (i + 1) as u32,
            0x8000_0000 | lang_off as u32,
        );
    }

    // RT_GROUP_ICON type dir
    write_dir_header(&mut rsrc, group_type_dir_off, 1);
    let group_lang_off = lang_dirs_off + count * lang_dir_size;
    write_dir_entry(
        &mut rsrc,
        group_type_dir_off + 16,
        1,
        0x8000_0000 | group_lang_off as u32,
    );

    // Language dirs + data entries + blobs
    let mut write_resource = |idx: usize, blob: &[u8]| {
        let lang_off = lang_dirs_off + idx * lang_dir_size;
        let data_entry_off = data_entries_off + idx * 16;

        write_dir_header(&mut rsrc, lang_off, 1);
        write_dir_entry(&mut rsrc, lang_off + 16, 0x0409, data_entry_off as u32);

        while !rsrc.len().is_multiple_of(4) {
            rsrc.push(0);
        }
        let blob_rva_in_rsrc = rsrc.len() as u32;
        rsrc.extend_from_slice(blob);

        rsrc[data_entry_off..data_entry_off + 4].copy_from_slice(&blob_rva_in_rsrc.to_le_bytes());
        rsrc[data_entry_off + 4..data_entry_off + 8]
            .copy_from_slice(&(blob.len() as u32).to_le_bytes());
        reloc_offsets.push(data_entry_off as u32);
    };

    for (idx, img) in images.iter().enumerate() {
        write_resource(idx, img);
    }
    write_resource(count, &group_data);

    while !rsrc.len().is_multiple_of(4) {
        rsrc.push(0);
    }

    // Assemble COFF object: File Header (20) + Section Header (40) + .rsrc + Relocs + Symtab + Strtab
    let raw_data_ptr = 20 + 40;
    let reloc_ptr = raw_data_ptr + rsrc.len();
    let symtab_ptr = reloc_ptr + reloc_offsets.len() * 10;

    let mut coff = Vec::with_capacity(symtab_ptr + 18 + 4);
    // IMAGE_FILE_HEADER
    coff.extend_from_slice(&machine.to_le_bytes());
    coff.extend_from_slice(&1u16.to_le_bytes()); // NumberOfSections
    coff.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    coff.extend_from_slice(&(symtab_ptr as u32).to_le_bytes());
    coff.extend_from_slice(&1u32.to_le_bytes()); // NumberOfSymbols
    coff.extend_from_slice(&0u16.to_le_bytes()); // SizeOfOptionalHeader
    coff.extend_from_slice(&0u16.to_le_bytes()); // Characteristics

    // IMAGE_SECTION_HEADER (.rsrc)
    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes()); // VirtualSize
    coff.extend_from_slice(&0u32.to_le_bytes()); // VirtualAddress
    coff.extend_from_slice(&(rsrc.len() as u32).to_le_bytes());
    coff.extend_from_slice(&(raw_data_ptr as u32).to_le_bytes());
    coff.extend_from_slice(&(reloc_ptr as u32).to_le_bytes());
    coff.extend_from_slice(&0u32.to_le_bytes()); // PointerToLinenumbers
    coff.extend_from_slice(&(reloc_offsets.len() as u16).to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes()); // NumberOfLinenumbers
    coff.extend_from_slice(&0x4000_0040u32.to_le_bytes()); // CNT_INITIALIZED_DATA | MEM_READ

    // Section raw data
    coff.extend_from_slice(&rsrc);

    // Relocations (10 bytes each)
    for rva_off in reloc_offsets {
        coff.extend_from_slice(&rva_off.to_le_bytes());
        coff.extend_from_slice(&0u32.to_le_bytes()); // SymbolTableIndex = 0 (.rsrc)
        coff.extend_from_slice(&reloc_type.to_le_bytes());
    }

    // Symbol table (18 bytes: `.rsrc` static section symbol)
    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes()); // Value
    coff.extend_from_slice(&1i16.to_le_bytes()); // SectionNumber = 1
    coff.extend_from_slice(&0u16.to_le_bytes()); // Type
    coff.push(3); // IMAGE_SYM_CLASS_STATIC
    coff.push(0); // NumberOfAuxSymbols

    // Empty string table (4 bytes)
    coff.extend_from_slice(&4u32.to_le_bytes());

    coff
}

fn write_dir_header(buf: &mut [u8], off: usize, num_id_entries: u16) {
    buf[off + 14..off + 16].copy_from_slice(&num_id_entries.to_le_bytes());
}

fn write_dir_entry(buf: &mut [u8], off: usize, name_or_id: u32, offset_to_data: u32) {
    buf[off..off + 4].copy_from_slice(&name_or_id.to_le_bytes());
    buf[off + 4..off + 8].copy_from_slice(&offset_to_data.to_le_bytes());
}

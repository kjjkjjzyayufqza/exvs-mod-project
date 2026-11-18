// Native bank authoring for EXVS Mod Project, author kjjkjjzyayufqza.
// Keep this implementation in its repository under AGENTS.md and LICENSE.

//! Lossless BANKTOC/record layout with editable proven fields. Opaque sections
//! and encoded PACK data use external payloads; their semantics are not guessed.

use super::pilot_voice_bank::{read_native_bank_layout, read_native_bank_identity,
    read_native_tone_record, native_tone_spans, native_tone_clock_offset,
    MAX_NATIVE_BANK_BYTES, MAX_NATIVE_TONE_SLOTS, CLOCK_MARKER};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, BTreeSet}, io::{self, Write}};

pub const NUS3BANK_JSON_FORMAT: &str = "exvs2.nus3bank.external";
const MAX_JSON_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct BankBlobRef { pub path:String, pub bytes:usize, pub sha256:String }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag="kind", rename_all="camelCase", deny_unknown_fields)]
pub enum ToneName {
    Live { name:String, padding:Vec<u8> },
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct ToneClock { pub n_samples:i32, pub loop_start:i32, pub loop_end:i32, pub loop_flag:i32 }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag="kind", rename_all="camelCase", deny_unknown_fields)]
pub enum ToneTail {
    Opaque { bytes:Vec<u8> },
    Clock { before:Vec<u8>, clock:ToneClock, after:Vec<u8> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct BankToneRecord {
    pub template_index:u32,
    pub presence_masks:Vec<u32>,
    pub name:ToneName,
    pub tail:ToneTail,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag="kind", rename_all="camelCase", deny_unknown_fields)]
pub enum ToneLayoutPiece {
    Record { record:u32 },
    Bytes { bytes:Vec<u8> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct BankToneTable {
    /// One record index per native table slot, retaining exact aliases/order.
    pub slots:Vec<u32>,
    pub records:Vec<BankToneRecord>,
    /// Physical record order and every unreferenced gap/trailer after the table.
    pub layout:Vec<ToneLayoutPiece>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag="kind", rename_all="camelCase", deny_unknown_fields)]
pub enum BankJsonSection {
    /// Complete untyped native section. Its tag is four bytes, not lossy text.
    Opaque { tag:[u8;4], payload:BankBlobRef },
    Identity { reserved:u32, name:String, padding:Vec<u8>, id:u32 },
    Tone { table:BankToneTable },
    Padding { bytes:Vec<u8> },
    Pack { payload:BankBlobRef },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct BankJsonDocument {
    pub format:String,
    pub sections:Vec<BankJsonSection>,
    pub trailing_data:Vec<u8>,
}

pub struct BankExternalBlob { pub reference:BankBlobRef, pub data:Vec<u8> }
pub struct BankJsonExport { pub json_text:String, pub blobs:Vec<BankExternalBlob> }
fn digest(bytes:&[u8])->String {format!("{:x}",Sha256::digest(bytes))}
struct BoundedJson { bytes:Vec<u8> }
impl Write for BoundedJson {
    fn write(&mut self, bytes:&[u8])->io::Result<usize> {
        if self.bytes.len().checked_add(bytes.len()).is_none_or(|end|end>MAX_JSON_BYTES) {
            return Err(io::Error::new(io::ErrorKind::InvalidData,"Bank JSON exceeds16MiB"));
        }
        self.bytes.extend_from_slice(bytes);Ok(bytes.len())
    }
    fn flush(&mut self)->io::Result<()> {Ok(())}
}
fn relative_path(path:&str)->Result<(),String> {
    if path.is_empty() || path.len()>4096 || path.contains(['\\',':']) || path.chars().any(char::is_control)
        || path.split('/').any(|part|part.is_empty() || matches!(part,"."|".."))
    {return Err("Bank payload path must use bounded normal relative '/' components".into());} Ok(())
}
fn add(left:usize,right:usize)->Result<usize,String>{left.checked_add(right).ok_or("Bank size overflow".into())}
fn uint(value:usize)->Result<u32,String>{u32::try_from(value).map_err(|_|"Bank size does not fit u32".into())}
fn field_size(name:&str,padding:&[u8],maximum:usize)->Result<usize,String>{
    if name.is_empty()||name.len()>maximum||name.as_bytes().contains(&0){return Err("Bank name is empty, too long or contains NUL".into());}
    let length=name.len()+1;let width=(length+4)&!3;
    if padding.len()!=width-length-1{return Err("Bank name padding length does not match its native aligned field".into());}Ok(width)
}
fn encode_name(out:&mut Vec<u8>,name:&str,padding:&[u8]) {
    out.push((name.len()+1)as u8);out.extend_from_slice(name.as_bytes());out.push(0);out.extend_from_slice(padding);
}
fn record_size(record:&BankToneRecord)->Result<usize,String>{
    let masks=&record.presence_masks;
    if masks.is_empty()||masks.len()>64||masks.last().is_none_or(|m|(*m as i32)<0)||masks[..masks.len()-1].iter().any(|m|(*m as i32)>=0){return Err("TONE presence masks have invalid continuation/termination".into());}
    let name_size=match &record.name {ToneName::Live{name,padding}=>field_size(name,padding,253)?,ToneName::Removed=>1};
    let tail=match &record.tail {
        ToneTail::Opaque{bytes}=>bytes.len(),
        ToneTail::Clock{before,after,..}=>{
            if matches!(record.name,ToneName::Removed){return Err("Removed TONE slot requires an opaque tail".into());}
            add(add(before.len(),24)?,after.len())?
        }
    };
    let size=add(add(4+masks.len()*4,name_size)?,tail)?;
    if size>MAX_NATIVE_BANK_BYTES{return Err("TONE record exceeds byte bound".into());}Ok(size)
}
fn encode_record(record:&BankToneRecord)->Result<Vec<u8>,String>{
    let mut out=Vec::with_capacity(record_size(record)?);out.extend(record.template_index.to_le_bytes());
    for mask in &record.presence_masks{out.extend(mask.to_le_bytes());}
    match &record.name{ToneName::Live{name,padding}=>encode_name(&mut out,name,padding),ToneName::Removed=>out.push(0xFF)}
    match &record.tail{
        ToneTail::Opaque{bytes}=>out.extend_from_slice(bytes),
        ToneTail::Clock{before,clock,after}=>{out.extend_from_slice(before);out.extend_from_slice(CLOCK_MARKER);
            for word in [clock.n_samples,clock.loop_start,clock.loop_end,clock.loop_flag]{out.extend(word.to_le_bytes());}out.extend_from_slice(after);}
    }
    // A supported field edit must retain the requested typed representation.
    if decode_record(&out)?!=*record{return Err("TONE edit changes its parsed name/clock layout; use the explicit supported representation".into());}
    Ok(out)
}
fn decode_record(bytes:&[u8])->Result<BankToneRecord,String>{
    let layout=read_native_tone_record(bytes)?;
    let name=match layout.name {Some(name)=>ToneName::Live{name:name.into(),padding:layout.name_padding.to_vec()},None=>ToneName::Removed};
    let tail=if let Some(name)=layout.name {
        match native_tone_clock_offset(layout.tail,name){
            Ok(Some(at))=>{let word=|offset:usize|i32::from_le_bytes(layout.tail[offset..offset+4].try_into().unwrap());
                ToneTail::Clock{before:layout.tail[..at-CLOCK_MARKER.len()].to_vec(),clock:ToneClock{n_samples:word(at),loop_start:word(at+4),loop_end:word(at+8),loop_flag:word(at+12)},after:layout.tail[at+16..].to_vec()}},
            Ok(None)|Err(_)=>ToneTail::Opaque{bytes:layout.tail.to_vec()},
        }
    }else{ToneTail::Opaque{bytes:layout.tail.to_vec()}};
    Ok(BankToneRecord{template_index:layout.template_index,presence_masks:layout.presence_masks,name,tail})
}

fn check_tone(table:&BankToneTable)->Result<usize,String>{
    if table.slots.len()>MAX_NATIVE_TONE_SLOTS||table.records.len()>MAX_NATIVE_TONE_SLOTS||table.layout.len()>MAX_NATIVE_TONE_SLOTS*2+1{return Err("TONE slot/record/layout bound exceeded".into());}
    let mut used=BTreeSet::new();for index in &table.slots{if *index as usize>=table.records.len(){return Err("TONE slot references an absent record".into());}used.insert(*index);}
    if used.len()!=table.records.len(){return Err("TONE record is not referenced by any native slot".into());}
    let sizes=table.records.iter().map(record_size).collect::<Result<Vec<_>,_>>()?;
    let mut placed=BTreeSet::new();let mut size=4+table.slots.len()*8;
    for piece in &table.layout {size=add(size,match piece{
        ToneLayoutPiece::Bytes{bytes}=>bytes.len(),
        ToneLayoutPiece::Record{record}=>{if *record as usize!=placed.len()||!placed.insert(*record){return Err("TONE records must occur once in physical array order; use table-slot aliases".into());}*sizes.get(*record as usize).ok_or("TONE layout references an absent record")?},
    })?;}
    if placed!=used{return Err("TONE physical layout omits a record".into());}Ok(size)
}
fn encode_tone(table:&BankToneTable)->Result<Vec<u8>,String>{
    let total=check_tone(table)?;if total>MAX_NATIVE_BANK_BYTES{return Err("TONE exceeds native byte bound".into());}
    let table_end=4+table.slots.len()*8;let mut out=Vec::with_capacity(total);out.resize(table_end,0);out[..4].copy_from_slice(&uint(table.slots.len())?.to_le_bytes());
    let mut positions=vec![(0usize,0usize);table.records.len()];
    for piece in &table.layout{match piece{
        ToneLayoutPiece::Bytes{bytes}=>out.extend_from_slice(bytes),
        ToneLayoutPiece::Record{record}=>{let native=encode_record(&table.records[*record as usize])?;positions[*record as usize]=(out.len(),native.len());out.extend(native);},
    }}
    for (slot,index) in table.slots.iter().enumerate(){let(at,size)=positions[*index as usize];let dest=4+slot*8;out[dest..dest+4].copy_from_slice(&uint(at)?.to_le_bytes());out[dest+4..dest+8].copy_from_slice(&uint(size)?.to_le_bytes());}
    native_tone_spans(&out)?;Ok(out)
}
fn decode_tone(bytes:&[u8])->Result<BankToneTable,String>{
    let spans=native_tone_spans(bytes)?;let mut unique=spans.clone();unique.sort_unstable();unique.dedup();
    let mut cursor=4+spans.len()*8;let mut records=Vec::new();let mut layout=Vec::new();let mut by_span=BTreeMap::new();
    for (at,size) in unique{
        if at<cursor{return Err("Partially overlapping TONE records are unsupported; exact slot aliases are retained".into());}
        if at>cursor{layout.push(ToneLayoutPiece::Bytes{bytes:bytes[cursor..at].to_vec()});}
        let index=uint(records.len())?;by_span.insert((at,size),index);records.push(decode_record(&bytes[at..at+size])?);layout.push(ToneLayoutPiece::Record{record:index});cursor=at+size;
    }
    if cursor<bytes.len(){layout.push(ToneLayoutPiece::Bytes{bytes:bytes[cursor..].to_vec()});}
    let slots=spans.iter().map(|span|by_span.get(span).copied().ok_or("TONE span lost".into())).collect::<Result<Vec<_>,String>>()?;
    Ok(BankToneTable{slots,records,layout})
}

fn section_tag(section:&BankJsonSection)->[u8;4]{match section{BankJsonSection::Opaque{tag,..}=>*tag,BankJsonSection::Identity{..}=>*b"BINF",BankJsonSection::Tone{..}=>*b"TONE",BankJsonSection::Padding{..}=>*b"JUNK",BankJsonSection::Pack{..}=>*b"PACK"}}
fn reference(section:&BankJsonSection)->Option<&BankBlobRef>{match section{BankJsonSection::Opaque{payload,..}|BankJsonSection::Pack{payload}=>Some(payload),_=>None}}
fn check_document(document:&BankJsonDocument)->Result<usize,String>{
    if document.format!=NUS3BANK_JSON_FORMAT||document.sections.len()>256{return Err("Unsupported bank JSON format or section count".into());}
    let mut total=24+document.sections.len()*16;let mut paths=BTreeMap::<String,(usize,String)>::new();
    for section in &document.sections{
        if let Some(blob)=reference(section){relative_path(&blob.path)?;if blob.bytes>MAX_NATIVE_BANK_BYTES||blob.sha256.len()!=64||!blob.sha256.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Bank payload size/hash invalid".into());}
            let metadata=(blob.bytes,blob.sha256.to_ascii_lowercase());if let Some(prior)=paths.insert(blob.path.to_ascii_lowercase(),metadata.clone()){if prior!=metadata{return Err("Shared bank path has conflicting metadata".into());}}}
        let size=match section{
            BankJsonSection::Opaque{tag,payload}=>{if matches!(tag,b"TONE"|b"PACK"|b"JUNK"){return Err("TONE/PACK/JUNK must use their explicit JSON section representation".into());}payload.bytes},
            BankJsonSection::Pack{payload}=>payload.bytes,
            BankJsonSection::Identity{name,padding,..}=>12+field_size(name,padding,254)?,
            BankJsonSection::Tone{table}=>check_tone(table)?,BankJsonSection::Padding{bytes}=>bytes.len(),
        };total=add(total,size)?;
    }
    total=add(total,document.trailing_data.len())?;if total>MAX_NATIVE_BANK_BYTES{return Err("Bank native output exceeds64MiB".into());}Ok(total)
}
fn encode_sections<F>(document:&BankJsonDocument,mut resolve:F)->Result<Vec<u8>,String>
where F:FnMut(&BankBlobRef)->Result<Vec<u8>,String>{
    let total=check_document(document)?;let mut bodies=Vec::with_capacity(document.sections.len());
    for section in &document.sections{
        let body=match section{
            BankJsonSection::Opaque{payload,..}|BankJsonSection::Pack{payload}=>{let data=resolve(payload)?;if data.len()!=payload.bytes||!digest(&data).eq_ignore_ascii_case(&payload.sha256){return Err(format!("Bank payload size/SHA-256 mismatch:{}",payload.path));}data},
            BankJsonSection::Identity{reserved,name,padding,id}=>{let mut data=Vec::new();data.extend(reserved.to_le_bytes());data.extend(3u32.to_le_bytes());encode_name(&mut data,name,padding);data.extend(id.to_le_bytes());read_native_bank_identity(&data)?;data},
            BankJsonSection::Tone{table}=>encode_tone(table)?,BankJsonSection::Padding{bytes}=>bytes.clone(),
        };bodies.push(body);
    }
    let mut out=Vec::with_capacity(total);out.extend_from_slice(b"NUS3");out.extend(uint(total-8)?.to_le_bytes());out.extend_from_slice(b"BANKTOC ");out.extend(uint(4+document.sections.len()*8)?.to_le_bytes());out.extend(uint(document.sections.len())?.to_le_bytes());
    for(section,body)in document.sections.iter().zip(&bodies){out.extend(section_tag(section));out.extend(uint(body.len())?.to_le_bytes());}
    for(section,body)in document.sections.iter().zip(bodies){out.extend(section_tag(section));out.extend(uint(body.len())?.to_le_bytes());out.extend(body);}out.extend_from_slice(&document.trailing_data);
    if out.len()!=total{return Err("Bank writer size accounting differs".into());}let native=read_native_bank_layout(&out)?;
    if native.sections.len()!=document.sections.len()||native.trailing!=document.trailing_data{return Err("Bank native framing readback differs".into());}
    for (section,actual) in document.sections.iter().zip(&native.sections){
        if section_tag(section)!=actual.magic{return Err("Bank native section order changed".into());}
        match section{
            BankJsonSection::Identity{reserved,name,padding,id}=>{let value=read_native_bank_identity(actual.payload)?;if value.reserved!=*reserved||value.name!=name||value.name_padding!=padding||value.id!=*id{return Err("Bank identity edit lost a native field".into());}},
            BankJsonSection::Tone{table}=>{if decode_tone(actual.payload)?!=*table{return Err("TONE layout/edit does not survive native readback".into());}},
            _=>{},
        }
    }
    Ok(out)
}

pub fn build_native_bank_json<F>(text:&str,resolve:F)->Result<Vec<u8>,String>
where F:FnMut(&BankBlobRef)->Result<Vec<u8>,String>{
    if text.len()>MAX_JSON_BYTES{return Err("Bank JSON exceeds16MiB".into());}
    let document:BankJsonDocument=serde_json::from_str(text).map_err(|e|format!("Invalid bank JSON:{e}"))?;
    encode_sections(&document,resolve)
}

pub fn export_native_bank_json(bytes:&[u8],payload_prefix:&str)->Result<BankJsonExport,String>{
    relative_path(payload_prefix)?;let native=read_native_bank_layout(bytes)?;let mut blobs=Vec::new();let mut sections=Vec::new();
    for(index,section)in native.sections.iter().enumerate(){
        let mut external=|role:&str|{let reference=BankBlobRef{path:format!("{payload_prefix}.section-{index:03}.{role}.bin"),bytes:section.payload.len(),sha256:digest(section.payload)};blobs.push(BankExternalBlob{reference:reference.clone(),data:section.payload.to_vec()});reference};
        let value=match &section.magic{
            b"BINF"=>match read_native_bank_identity(section.payload){Ok(identity)=>BankJsonSection::Identity{reserved:identity.reserved,name:identity.name.into(),padding:identity.name_padding.to_vec(),id:identity.id},Err(_)=>BankJsonSection::Opaque{tag:section.magic,payload:external("opaque")}},
            b"TONE"=>BankJsonSection::Tone{table:decode_tone(section.payload)?},
            b"JUNK"=>BankJsonSection::Padding{bytes:section.payload.to_vec()},
            b"PACK"=>BankJsonSection::Pack{payload:external("pack")},
            _=>BankJsonSection::Opaque{tag:section.magic,payload:external("opaque")},
        };sections.push(value);
    }
    let document=BankJsonDocument{format:NUS3BANK_JSON_FORMAT.into(),sections,trailing_data:native.trailing.to_vec()};
    let rebuilt=encode_sections(&document,|reference|blobs.iter().find(|blob|blob.reference==*reference).map(|blob|blob.data.clone()).ok_or("Exported bank payload missing".into()))?;
    if rebuilt!=bytes{return Err("Bank JSON/external payload representation loses original native bytes".into());}
    let mut encoded=BoundedJson{bytes:Vec::new()};serde_json::to_writer_pretty(&mut encoded,&document).map_err(|e|e.to_string())?;encoded.write_all(b"\n").map_err(|e|e.to_string())?;
    let json_text=String::from_utf8(encoded.bytes).map_err(|e|e.to_string())?;
    Ok(BankJsonExport{json_text,blobs})
}

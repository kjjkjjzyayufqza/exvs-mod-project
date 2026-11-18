//! Explicit readback/re-upload composition for EXVS Mod Project's OB shaders.
//! kjjkjjzyayufqza's in-tree work retains AGENTS.md and LICENSE.
//! This service establishes no native live-buffer or zero-copy binding claim.

use super::force_effect_compute::{
    run_software_compute, validate_compute_plan, BufferKind, ComputeAdmission, ComputePlan,
    ComputeResult,
};
use super::force_effect_draw::{
    run_software_draw, validate_draw_plan, BindingKind, DrawAdmission, DrawBufferKind, DrawPlan,
    DrawResult, DrawStage, ResourceRef,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const PIPELINE_DATA_BUDGET: u64 = 64 * 1024 * 1024;
fn fail(value: impl std::fmt::Display) -> String {
    format!("Force software pipeline: {value}")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PipelineTransfer {
    pub step: usize,
    pub source_buffer: usize,
    pub destination_buffer: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PipelineCount {
    pub step: usize,
    pub buffer: usize,
    pub byte_offset: u32,
    pub max_count: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PipelineExtentCount {
    pub stage: DrawStage,
    pub slot: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PipelinePlan {
    pub compute: ComputePlan,
    /// Already-valid maximum-count template. GPU output replaces explicit buffers.
    pub draw: DrawPlan,
    pub transfers: Vec<PipelineTransfer>,
    pub count: Option<PipelineCount>,
    pub extent_counts: Vec<PipelineExtentCount>,
}
#[derive(Debug, Serialize)]
pub struct PipelineAdmission {
    pub compute: ComputeAdmission,
    pub draw: DrawAdmission,
    pub retained_draw_copy_bytes: u64,
    pub retained_transfer_bytes: u64,
    pub accounted_bytes: u64,
}
#[derive(Debug, Serialize)]
pub struct PipelineTransferReceipt {
    pub step: usize,
    pub source_buffer: usize,
    pub destination_buffer: usize,
    /// Exact bytes copied into the draw buffer, retained for independent checks.
    pub bytes: Vec<u8>,
}
#[derive(Debug, Serialize)]
pub struct PipelineCountReceipt {
    pub step: usize,
    pub buffer: usize,
    pub byte_offset: u32,
    pub max_count: u32,
    pub actual_count: u32,
}
#[derive(Debug, Serialize)]
pub enum PipelineDrawStatus {
    Executed,
    SkippedZeroCount,
}
#[derive(Debug, Serialize)]
pub struct PipelineResult {
    pub admission: PipelineAdmission,
    pub compute: ComputeResult,
    pub draw: Option<DrawResult>,
    pub draw_status: PipelineDrawStatus,
    pub transfers: Vec<PipelineTransferReceipt>,
    pub count: Option<PipelineCountReceipt>,
}

fn add(sum: &mut u64, bytes: u64) -> Result<(), String> {
    *sum = sum
        .checked_add(bytes)
        .filter(|&n| n <= PIPELINE_DATA_BUDGET)
        .ok_or_else(|| fail("combined retained/input/device/readback data exceeds64MiB"))?;
    Ok(())
}
fn source(
    plan: &PipelinePlan,
    step: usize,
    buffer: usize,
) -> Result<&super::force_effect_compute::ComputeBuffer, String> {
    if step >= plan.compute.steps.len() {
        return Err(fail("capture step outside plan"));
    }
    let source = plan
        .compute
        .buffers
        .get(buffer)
        .ok_or_else(|| fail("capture buffer outside plan"))?;
    if !source.capture {
        return Err(fail("source capture is not enabled"));
    }
    Ok(source)
}

/// Validates both stages and the composition before any device. Declared draw
/// read extents retain their caller-supplied, non-symbolic-execution meaning.
pub fn validate_pipeline_plan(plan: &PipelinePlan) -> Result<PipelineAdmission, String> {
    let compute = validate_compute_plan(&plan.compute)?;
    let draw = validate_draw_plan(&plan.draw)?;
    if plan.transfers.is_empty() || plan.transfers.len() > 64 || plan.extent_counts.len() > 128 {
        return Err(fail("transfer/count-binding cardinality"));
    }
    let mut destinations = BTreeSet::new();
    let mut sources = BTreeSet::new();
    let mut retained_transfer_bytes = 0;
    for transfer in &plan.transfers {
        let from = source(plan, transfer.step, transfer.source_buffer)?;
        let to = plan
            .draw
            .buffers
            .get(transfer.destination_buffer)
            .ok_or_else(|| fail("destination buffer outside draw"))?;
        if !destinations.insert(transfer.destination_buffer)
            || !sources.insert((transfer.step, transfer.source_buffer))
        {
            return Err(fail("duplicate/aliased transfer endpoint"));
        }
        let kinds_match = match (from.kind, to.kind) {
            (BufferKind::Constant, DrawBufferKind::Constant)
            | (BufferKind::TypedU32, DrawBufferKind::TypedU32) => true,
            (
                BufferKind::Structured { stride: a, .. },
                DrawBufferKind::Structured { stride: b },
            ) => a == b,
            _ => false,
        };
        if !kinds_match || from.bytes.len() != to.bytes.len() {
            return Err(fail("transfer kind/stride/exact capacity differs"));
        }
        if ![&plan.draw.vertex_shader, &plan.draw.pixel_shader]
            .iter()
            .any(|shader| {
                shader
                    .bindings
                    .iter()
                    .any(|b| b.resource == ResourceRef::Buffer(transfer.destination_buffer))
            })
        {
            return Err(fail("transfer destination has no draw binding"));
        }
        add(&mut retained_transfer_bytes, from.bytes.len() as u64)?;
    }
    if let Some(count) = &plan.count {
        if !(1..=16).contains(&count.max_count) || count.max_count != plan.draw.instance_count {
            return Err(fail(
                "count maximum must equal valid template instance count in1..16",
            ));
        }
        let from = source(plan, count.step, count.buffer)?;
        if !matches!(from.kind, BufferKind::TypedU32 | BufferKind::Raw)
            || count.byte_offset % 4 != 0
            || count
                .byte_offset
                .checked_add(4)
                .is_none_or(|end| end as usize > from.bytes.len())
        {
            return Err(fail("count capture type/alignment/extent"));
        }
    } else if !plan.extent_counts.is_empty() {
        return Err(fail(
            "extent-count bindings require an actual count capture",
        ));
    }
    let mut seen = BTreeSet::new();
    for binding in &plan.extent_counts {
        if !seen.insert((binding.stage, binding.slot)) {
            return Err(fail("duplicate extent-count binding"));
        }
        let count = plan.count.as_ref().ok_or_else(|| fail("count absent"))?;
        let extent = plan
            .draw
            .read_extents
            .iter()
            .find(|e| e.stage == binding.stage && e.slot == binding.slot)
            .ok_or_else(|| fail("extent-count binding has no explicit read extent"))?;
        if extent.element_count != count.max_count {
            return Err(fail("extent count differs from declared maximum"));
        }
        let shader = match binding.stage {
            DrawStage::Vertex => &plan.draw.vertex_shader,
            DrawStage::Pixel => &plan.draw.pixel_shader,
        };
        let resource = shader
            .bindings
            .iter()
            .find(|b| b.kind == BindingKind::Read && b.slot == binding.slot)
            .ok_or_else(|| fail("extent-count binding has no read resource"))?;
        if !matches!(resource.resource,ResourceRef::Buffer(i) if destinations.contains(&i)) {
            return Err(fail(
                "counted extent must refer to an actual transferred buffer",
            ));
        }
    }
    // Both input plans remain alive. The temporary draw-plan clone and transfer
    // receipts coexist with retained compute captures; count them separately.
    let retained_draw_copy_bytes = draw.input_bytes;
    let mut accounted_bytes = 0;
    for bytes in [
        compute.accounted_bytes,
        draw.accounted_bytes,
        retained_draw_copy_bytes,
        retained_transfer_bytes,
    ] {
        add(&mut accounted_bytes, bytes)?;
    }
    Ok(PipelineAdmission {
        compute,
        draw,
        retained_draw_copy_bytes,
        retained_transfer_bytes,
        accounted_bytes,
    })
}

fn captured(result: &ComputeResult, step: usize, buffer: usize) -> Result<&[u8], String> {
    let mut steps = result.captures.iter().filter(|c| c.step == step);
    let capture = steps
        .next()
        .ok_or_else(|| fail("executed step capture missing"))?;
    if steps.next().is_some() {
        return Err(fail("duplicate executed step capture"));
    }
    let mut buffers = capture.buffers.iter().filter(|b| b.buffer == buffer);
    let bytes = &buffers
        .next()
        .ok_or_else(|| fail("executed buffer capture missing"))?
        .bytes;
    if buffers.next().is_some() {
        return Err(fail("duplicate executed buffer capture"));
    }
    Ok(bytes)
}

/// Executes original compute, copies its actual captured bytes, then executes
/// original draw. This is CPU readback/re-upload, not a live native resource join.
/// Call only inside the shared deadline/job-memory-supervised software worker.
pub fn run_software_pipeline(plan: &PipelinePlan) -> Result<PipelineResult, String> {
    let admission = validate_pipeline_plan(plan)?;
    let compute = run_software_compute(&plan.compute)?;
    let mut draw = plan.draw.clone();
    let mut transfers = Vec::with_capacity(plan.transfers.len());
    for transfer in &plan.transfers {
        let bytes = captured(&compute, transfer.step, transfer.source_buffer)?;
        if bytes.len() != draw.buffers[transfer.destination_buffer].bytes.len() {
            return Err(fail("executed transfer byte count differs"));
        }
        draw.buffers[transfer.destination_buffer]
            .bytes
            .clone_from_slice(bytes);
        transfers.push(PipelineTransferReceipt {
            step: transfer.step,
            source_buffer: transfer.source_buffer,
            destination_buffer: transfer.destination_buffer,
            bytes: bytes.to_vec(),
        });
    }
    let count = if let Some(spec) = &plan.count {
        let bytes = captured(&compute, spec.step, spec.buffer)?;
        let at = spec.byte_offset as usize;
        let end = at
            .checked_add(4)
            .filter(|&end| end <= bytes.len())
            .ok_or_else(|| fail("executed count bytes absent"))?;
        let actual = u32::from_le_bytes(bytes[at..end].try_into().map_err(fail)?);
        if actual > spec.max_count {
            return Err(fail(format!(
                "actual GPU count {actual} exceeds declared maximum {}; no clamp applied",
                spec.max_count
            )));
        }
        draw.instance_count = actual;
        for binding in &plan.extent_counts {
            let extent = draw
                .read_extents
                .iter_mut()
                .find(|e| e.stage == binding.stage && e.slot == binding.slot)
                .ok_or_else(|| fail("validated extent disappeared"))?;
            extent.element_count = actual;
        }
        Some(PipelineCountReceipt {
            step: spec.step,
            buffer: spec.buffer,
            byte_offset: spec.byte_offset,
            max_count: spec.max_count,
            actual_count: actual,
        })
    } else {
        None
    };
    if draw.instance_count == 0 {
        return Ok(PipelineResult {
            admission,
            compute,
            draw: None,
            draw_status: PipelineDrawStatus::SkippedZeroCount,
            transfers,
            count,
        });
    }
    let rendered = run_software_draw(&draw)?;
    Ok(PipelineResult {
        admission,
        compute,
        draw: Some(rendered),
        draw_status: PipelineDrawStatus::Executed,
        transfers,
        count,
    })
}

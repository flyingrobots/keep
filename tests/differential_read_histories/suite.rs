//! This module owns the composition of the differential read-history laws:
//! the generator, reducer and fault-detection laws on every platform, and
//! the laws that need a durable store on the admitted filesystem platforms.

#[path = "content_set.rs"]
mod content_set;
#[path = "differential_law.rs"]
mod differential_law;
#[path = "divergent_reads.rs"]
mod divergent_reads;
#[path = "fault_detection_laws.rs"]
mod fault_detection_laws;
#[path = "generator_laws.rs"]
mod generator_laws;
#[path = "history_generator.rs"]
mod history_generator;
#[path = "history_reduction.rs"]
mod history_reduction;
#[path = "history_runner.rs"]
mod history_runner;
#[path = "identity_enumeration.rs"]
mod identity_enumeration;
#[path = "near_miss_identity.rs"]
mod near_miss_identity;
#[path = "observation.rs"]
mod observation;
#[path = "observed_output.rs"]
mod observed_output;
#[path = "observed_reads.rs"]
mod observed_reads;
#[path = "output_sink.rs"]
mod output_sink;
#[path = "range_draw.rs"]
mod range_draw;
#[path = "read_operation.rs"]
mod read_operation;
#[path = "recorded_seeds.rs"]
mod recorded_seeds;
#[path = "reference_population.rs"]
mod reference_population;
#[path = "seeded_stream.rs"]
mod seeded_stream;
#[path = "step_shape.rs"]
mod step_shape;
#[path = "subjects.rs"]
mod subjects;

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "adapter_agreement_laws.rs"]
mod adapter_agreement_laws;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "durable_observed_reads.rs"]
mod durable_observed_reads;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "durable_population.rs"]
mod durable_population;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "../segment_filesystem_stage/sandbox.rs"]
#[allow(
    dead_code,
    reason = "these laws let the sandbox remove itself on drop and never observe the removal error"
)]
mod durable_sandbox;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "../support/populated_store.rs"]
#[allow(
    dead_code,
    reason = "each consumer uses a subset of the shared builder; none reads every receipt"
)]
mod populated_store;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "specified_example_catalogue.rs"]
mod specified_example_catalogue;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "specified_outcome.rs"]
mod specified_outcome;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "specified_read_examples.rs"]
mod specified_read_examples;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "specified_scene.rs"]
mod specified_scene;

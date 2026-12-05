mod chip;

mod bindings {
    use crate::error::to_js_error;
    use crate::gpio::chip::open_default_chip;
    use gpiocdev::Request;
    use gpiocdev::line::{Bias, EdgeDetection, EdgeKind, Value};
    use gpiocdev::tokio::AsyncRequest;
    use napi::bindgen_prelude::*;
    use napi_derive::napi;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::select;
    use tokio::time::sleep;
    use tokio_util::sync::CancellationToken;

    const CONSUMER: &str = "node-gpio";

    #[napi(string_enum)]
    /// Direction of a GPIO line.
    pub enum PinMode {
        Input,
        Output,
    }

    #[napi(string_enum)]
    pub enum ReadEdge {
        /// Inactive to active.
        Rising,
        /// Active to inactive.
        Falling,
        Both,
    }

    #[napi(string_enum)]
    pub enum PinBias {
        PullUp,
        PullDown,
        Disabled,
    }

    #[napi(object)]
    pub struct PinOptions {
        /// Line offset on the chip. On a Raspberry Pi this is the BCM GPIO number,
        /// not the header pin number.
        pub pin_number: u32,
        #[napi(ts_type = "PinMode | `${PinMode}`")]
        /// Operating mode for selected pin.
        /// Input - to read value
        /// Output - to write value
        pub mode: PinMode,
        /// Path to the GPIO chip, for example `/dev/gpiochip4`.
        /// Defaults to `/dev/gpiochip0` when it is a Raspberry Pi SoC GPIO controller.
        pub chip: Option<String>,
        #[napi(ts_type = "ReadEdge | `${ReadEdge}`")]
        /// Edge detection, input pins only.
        pub read_edge: Option<ReadEdge>,
        /// Logical state driven on request, output pins only. Defaults to inactive.
        pub initial_value: Option<bool>,
        /// Treats low physical level as active.
        pub inverted: Option<bool>,
        /// Set the debounce period in milliseconds for the selected Pin.
        /// A value of zero means no debounce.
        pub debounce_period: Option<f64>,
        #[napi(ts_type = "PinBias | `${PinBias}`")]
        /// Set the bias setting for the selected pin.
        pub bias: Option<PinBias>,
    }

    #[napi]
    /// A GPIO line requested from the kernel. The line stays reserved until `close()` is called.
    pub struct Pin {
        request: Option<Arc<AsyncRequest>>,
        pin_number: u32,
        is_output: bool,
        edge: Option<ReadEdge>,
        cancel: CancellationToken,
    }

    #[napi]
    /// Requests the line. Throws if the chip cannot be opened or the line is already in use.
    impl Pin {
        #[napi(constructor)]
        pub fn new(options: PinOptions) -> Result<Self> {
            let is_output = matches!(options.mode, PinMode::Output);

            let chip = match &options.chip {
                Some(path) => PathBuf::from(path),
                None => open_default_chip()?,
            };

            let debounce_micros = (options.debounce_period.unwrap_or(0.0) * 1000.0) as u32;

            let mut builder = Request::builder();
            builder
                .on_chip(chip)
                .with_consumer(CONSUMER)
                .with_line(options.pin_number)
                .with_debounce_period(Duration::from_micros(debounce_micros.into()))
                .with_bias(to_bias(&options.bias));

            if options.inverted.unwrap_or(false) {
                builder.as_active_low();
            }

            match (is_output, &options.read_edge) {
                (true, _) => builder.as_output(options.initial_value.unwrap_or(false).into()),
                (false, Some(edge)) => builder
                    .as_input()
                    .with_edge_detection(to_edge_detection(edge)),
                (false, None) => builder.as_input(),
            };

            let request = builder.request().map_err(to_js_error)?;

            let cancel = CancellationToken::new();

            Ok(Self {
                request: Some(Arc::new(within_runtime_if_available(|| request.into()))),
                pin_number: options.pin_number,
                edge: options.read_edge,
                is_output,
                cancel,
            })
        }

        #[napi]
        /// Returns the logical value of the line. On an output pin, returns the value being driven.
        pub fn read(&self) -> Result<bool> {
            let result = self
                .request()?
                .value(self.pin_number)
                .map_err(to_js_error)?;
            Ok(result == Value::Active)
        }

        #[napi]
        /// Drives the line to the given logical value. Throws on an input pin.
        pub fn write(&self, value: bool) -> Result<()> {
            if !self.is_output {
                return Err(Error::from_reason("pin is requested as input"));
            }

            self.request()?
                .set_value(self.pin_number, value.into())
                .map_err(to_js_error)
        }

        #[napi]
        /// Releases the line and rejects any pending `readEdge()`.
        /// Every other method throws after this call.
        pub fn close(&mut self) {
            self.request = None;
            self.cancel.cancel();
        }

        fn async_request(&self) -> Result<&Arc<AsyncRequest>> {
            self.request
                .as_ref()
                .ok_or_else(|| Error::from_reason(format!("pin {} is closed", self.pin_number)))
        }

        fn request(&self) -> Result<&Request> {
            let async_request = &**self.async_request()?;
            Ok(async_request.as_ref())
        }

        #[napi]
        /// Waits for the next edge event and resolves with the value the line changed to:
        /// `true` for a rising edge, `false` for a falling edge.
        /// Resolves with `null` if no edge arrives within `timeoutMs`.
        ///
        /// Rejects if the pin is an output, was created without `readEdge`, is closed,
        /// or gets closed while waiting.
        pub fn read_edge<'env>(
            &self,
            env: &'env Env,
            timeout_ms: u32,
        ) -> Result<PromiseRaw<'env, Option<bool>>> {
            let async_request = self.async_request()?.clone();

            if self.is_output {
                return Err(Error::from_reason(format!(
                    "Edge reading unavailable on pin {}: pin is set to output",
                    self.pin_number
                )));
            }

            if self.edge.is_none() {
                return Err(Error::from_reason(format!(
                    "Edge reading unavailable on pin {}: reading edge is not set",
                    self.pin_number
                )));
            }

            let cancel = self.cancel.clone();
            let pin_number = self.pin_number;

            env.spawn_future(async move {
                select! {
                _ = cancel.cancelled() => Err(Error::from_reason(format!("pin {} is closed", pin_number))),
                _ = sleep(Duration::from_millis(timeout_ms.into())) => Ok(None),
                event = async_request.read_edge_event() => {
                    let kind = event.map_err(to_js_error)?.kind;
                    Ok(Some(kind == EdgeKind::Rising))
                },
            }
            })
        }
    }

    fn to_edge_detection(edge: &ReadEdge) -> EdgeDetection {
        match edge {
            ReadEdge::Rising => EdgeDetection::RisingEdge,
            ReadEdge::Falling => EdgeDetection::FallingEdge,
            ReadEdge::Both => EdgeDetection::BothEdges,
        }
    }

    fn to_bias(bias: &Option<PinBias>) -> Bias {
        match bias.as_ref() {
            Some(PinBias::Disabled) => Bias::Disabled,
            Some(PinBias::PullDown) => Bias::PullDown,
            Some(PinBias::PullUp) => Bias::PullUp,
            None => Bias::Disabled,
        }
    }
}

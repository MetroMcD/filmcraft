# Magnetic Mask: how it works and how to put a model behind it

**Use:** select a clip, Easy ▸ Magnetic Mask, click the subject in the Program monitor. The outline
becomes a mask on the clip's Opacity effect (Effect Controls shows it as *Mask (n)*) and is tracked
through the clip in the background. Feather, grow/shrink and invert are the normal mask controls.
Command: `easy.cutout {"clip":id,"x":0..1,"y":0..1,"in":"picture"|"sequence","time":ticks?,"feather":px?,"track":bool?}`.

**What the built-in segmenter does:** it reads one frame of the clip, grows a region from the
click over pixels of a similar colour (Euclidean distance in RGB ≤ 46 of 255, on a 96-cell-wide
grid), traces the outline of that region and simplifies it to a handful of points. It finds nothing,
and the command says so without changing anything, when the click is on something the size of a
speck or on nearly the whole picture. It works best on a subject whose colour differs from its
surroundings and does not know what a person is.

**Replacing it:** implement `easy_analysis::Segmenter`
(`fn segment(&self, frame: &VideoFrame, seed: (f64, f64)) -> Option<Vec<[f64; 2]>>`: a closed polygon
in pixels of `frame`) and assign it to `Session::segmenter`. Nothing else changes: the command,
the tracking and the undo step stay as they are. A model would be run with `candle`, which the
repository already uses for speech (`crates/speech`) and text to speech (`crates/tts`), so no new
runtime comes in. Open points before doing it: which model (and its licence), where the file is
stored (not in the repository), and downloading it with a checksum as the speech models are.

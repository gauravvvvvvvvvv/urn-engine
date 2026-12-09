# ADR 0001. Keep coupled document and rendering ownership in Servo

Keep Servo's script, DOM tracing, style and layout coupled while Urn owns the embedder surface. Candidate ports must have an identified data boundary, a pinned provenance record and a regression fixture. CPU and memory costs enter the decision when a candidate adds conversions or copies. Isolate independent adapters before changing process topology. [Existing Servo ADR](../../adr/0001-servo.md)

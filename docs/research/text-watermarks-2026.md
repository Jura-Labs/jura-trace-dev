# Provider text watermarks: could Trace or Jura Check honestly report one?

Research note, Jura Labs CIC. 1 December 2026.

Status: investigation only. This is not a planned feature and nothing will be built in this release. Every source was read on 1 December 2026; reference numbers [S1] and so on point to the Sources section.

## Short answer

Yes, but only on narrow terms, and not today. Several providers now put a keyed statistical watermark into generated text. In every case we found, checking for it needs the provider's secret key or the provider's own detector service. No provider offers a text detector that Jura Labs could use today. A local, keyless check is not possible by design. Statistical "AI text detection" is not a substitute and stays out of scope.

## 1. Which text watermarks exist, and who can check them

| Provider | Text marking today | Who can check it | Local check without provider keys? |
|---|---|---|---|
| Google (SynthID Text) | Gemini app and web text is watermarked [S6]. A forum reply in August 2026 said Gemini API and AI Studio text is also watermarked [S9]. The poster's role was not labelled, so this is not confirmed as an official Google statement. | Open code can mark and detect, but detection needs the watermarking keys and a Bayesian detector trained for that configuration [S4, S5]. The public SynthID Detector checks images, video and audio, not text [S7, S6]. A November 2026 forum reply said there is no public or self-service tool for Gemini API text (role not labelled) [S9]. | No. Google's keys are not public. |
| Anthropic (Claude) | Supported Claude models mark text "wherever Claude is offered, worldwide". Models launched on or after 2 August 2026 support it from launch, and older ones are being added [S10]. The method is "a version of the SynthID-Text approach" [S11]. | "Watermark detection is currently in private preview" for eligible organisations, which include regulators, law enforcement, media, fact-checkers and independent researchers. Access is by request form [S10, S11]. The October 2026 internal review's "private preview" is therefore confirmed. | No. Anthropic says detection works for "anyone who has a key", and its key is not public [S11]. |
| OpenAI (textGrain) | ChatGPT and Codex text in the EU carries "an invisible statistical signal to the model's word choices". API marking is opt in and global [S13, S14]. | Researchers and expert organisations may apply, case by case. OpenAI says "we are not making it publicly available at launch" because of missed marks and false positives [S13]. | No. The signal is keyed [S14]. |
| Meta | TextSeal2 (arXiv, 29 October 2026) is a research watermark with released code [S16]. We found no Meta statement that Meta AI or Llama output is marked. Not confirmed. | Not confirmed. | Not applicable. |
| Microsoft | Its Microsoft 365 page covers watermarks and metadata for images, video and audio only. Text is not mentioned [S17]. Text marking in Copilot: not confirmed. | Not confirmed. | Not applicable. |
| Mistral | We found no published description of a text watermark in Mistral's documentation [S18]. Not confirmed either way. | Not confirmed. | Not applicable. |

**C2PA for text.** C2PA Technical Specification 2.3 (December 2025) added Appendix A.7, "Embedding Manifests into Unstructured Text". Section 9.2.4 binds a manifest carried "as a sequence of non-rendering Unicode characters" (variation selectors) with a data hash [S19]. This is signed metadata, not a watermark. A local app could verify it offline with a trust list, as Trace already does for images. But it is lost as soon as those characters are stripped, and we found no provider that emits it for chat text. OpenAI applies C2PA to exported PDFs, not to text [S14, S13]. Whether any major provider emits C2PA text manifests is not confirmed. We did not read the 2.4 specification.

**What would be sent where.** Provider detectors are hosted services, so the full text to be checked would go to that provider (Anthropic, OpenAI or Google) under that provider's terms. None of the detector terms were public to us. What each service logs or retains is not confirmed. For context, a trade press report says the SynthID Detector keeps a signature of each upload for 24 hours and bans automated bulk checks [S8]. That is secondary reporting, covers media rather than text, and is not confirmed from Google's own terms.

**Regulatory pull.** The EU Code of Practice on transparency of AI-generated content was published on 10 June 2026, and the AI Act's transparency duties apply from 2 August 2026 [S20]. According to the Bundesnetzagentur summary, providers must let "civil society and media organisations" and independent researchers verify AI origin. They may do this through a public specification, a library or a cloud API, "generally ... free of charge", with exceptions for smaller providers. Very short text is exempt from watermarking [S21]. We have not read the Code text itself, so the detail is not confirmed from the primary document. If it holds, Jura Labs (a CIC serving media and civil society) is the kind of party detectors are meant to reach.

## 2. False positives: two different things

**Watermark detection** is a keyed hypothesis test. The provider knows the key, so it can set a threshold on unwatermarked text and measure its false positive rate. The Nature paper reports detection at a fixed false positive rate (for example 1%), with the threshold set empirically [S3]. OpenAI reports about 80% detection for 200-token passages and about 95% for 400-token passages, at a 1% false positive rate [S13]. Two cautions follow. The rate is the provider's figure, set by the provider, and Anthropic publishes none [S11]. And OpenAI itself withholds public access "given the risk of missed watermarks and false positives" [S13]. A third party cannot measure or tune the rate. It can only repeat what the provider's detector reports.

**Statistical "AI text detection"** has no key. It guesses from style. The EMNLP 2026 study the internal review cited is Park, Jeong and Kim, "Style as a Confound: False Positives in AI Detection of Non-Native Academic Writing" (EMNLP 2026 Industry Track, pages 1872 to 1887) [S1, S2]. Corrections to the review's description:

* It uses 135,389 document *pairs* (non-native academic manuscripts and their professionally edited versions, 2018 to 2025), not 135,389 separate texts [S2].
* Human-text false positive rates of 0.0% to 100.0% across 13 open detectors were measured on the 104,752 pre-ChatGPT pairs, at a fixed 0.5 threshold. Binoculars scored 0.0% and Log-rank 100.0% [S2].
* Editing moved scores in both directions depending on the detector. Score shifts correlated with editing intensity [S2].
* There were no AI-generated controls and no commercial detectors, and the paper does not discuss watermarking [S2].

It shows that keyless detectors disagree wildly and respond to writing style. It supports the existing decision against statistical detection. It says nothing about keyed watermarks.

**Robustness limits of text watermarks (primary sources):**

* Paraphrasing and editing: the Nature authors say LLM paraphrasing weakens generative watermarks [S3]. OpenAI reports that replacing 10% of words with synonyms cut detection from about 92% to 66%, and replacing 25% cut it to 17% [S13]. Anthropic says light editing "probably won't remove the watermark completely" but a full rewrite will [S11].
* Short text: detection improves with length [S3]. Anthropic says it "doesn't work well on small samples" [S11]. OpenAI says short passages, code and factual or verbatim text may not carry a detectable mark [S14].
* Low entropy: where word choice is constrained, the watermark cannot steer choices. The Nature paper says so [S3], and OpenAI reports much lower detection for mathematics [S13].
* Translation: OpenAI and Anthropic's help article both list translation as a cause of lost reliability [S14, S10]. Anthropic separately says a translation *produced by Claude* carries a watermark [S11].
* Sampling settings: for six named older Claude models, setting `temperature`, `top_p` or `top_k` to non-default values may leave output unmarked [S12].
* Independent verification: Nemecek, Chaudhary and Ayday (arXiv, September 2026) say "no public tool can test the deployed systems" and call for interoperable detection and audits [S15].

## 3. Where it would live

Checking needs the provider's key, and no provider will hand its key to a third party. So the check can only be a call to the provider's detector. That rules out the offline Trace default.

* **Trace, Enhanced mode.** The user's own text would go straight from their machine to the provider's detector, with no Jura Labs server in the path. This fits the existing pattern for opt-in network features (for example BYOK reverse image search). But detector access is granted to organisations, not end users. Trace would need either the user's own approved credentials or a Jura Labs credential embedded in a desktop app. The second is not acceptable.
* **Jura Check.** Jura Labs would hold the approved credential and relay text to the provider. That makes Jura Labs an extra processor of what may be sensitive text, which brings retention, erasure and lawful basis duties, and whether the provider's terms permit relaying on behalf of the public is not confirmed.

If this ever happens, Jura Check is the more realistic home, because detector access goes to organisations. Trace Enhanced is the better privacy shape only if a provider offers per-user or public detection. Neither can do it today, because Jura Labs has no detector access.

## 4. The only wording it could support

Results must be per provider. Each provider has its own key, so a check for one says nothing about the others.

* Found: "A [provider] text watermark was found. [Provider]'s detector reported this at [provider]'s threshold." Then add the provider's own caveat. Anthropic says a mark means content "was processed by Claude, but is not fully conclusive", and cannot tell writing from heavy editing, proofreading or translation [S10, S11].
* Not found: "No [provider] text watermark was found."

What "not found" does not mean: that a person wrote the text; that no AI was used; that another provider's model was not used; or that the text was never marked (short, edited, paraphrased, low-entropy or older-model text may lose or never carry a mark). OpenAI: "The absence of a detected watermark does not prove human authorship" [S13]. Anthropic: "Lack of a detected mark doesn't mean the content wasn't AI-generated or processed" [S10].

Never: any statement about who wrote the text, a percentage "AI score", or a combined verdict across providers.

## 5. Recommendation

**Wait.** Do not build for v1.4.0. Keep the question open rather than drop it, and revisit at each minor release.

Reasons: no provider offers Jura Labs a text detector today. A local check is impossible by design, and the provider sets and holds the false positive rate. The EU Code points towards free detection for media and civil society [S21], and Anthropic and OpenAI both say access will widen [S10, S13], so dropping now would be premature.

Conditions that would move it to **build** (all needed):

1. A provider grants Jura Labs (or Trace users directly) detector access whose terms allow showing results to the public, and relaying where Jura Check is used.
2. The provider publishes its false positive rate, minimum length and known failure cases, so the wording in section 4 can carry them.
3. The provider's retention and logging terms for submitted text are published and acceptable under Jura Labs' privacy commitments.
4. The result can be shown per provider, with the wording in section 4 and nothing stronger.

Conditions that would move it to **drop**: providers keep detection restricted to regulators and internal compliance; detectors stay closed to independent testing [S15]; or terms forbid showing results to third parties. A separate, smaller option to watch: if providers begin emitting C2PA text manifests, verifying those offline in Trace fits the existing C2PA work far better than any watermark check.

## Not confirmed

* Whether Gemini API or Vertex AI text is watermarked, as an official Google statement (forum posts only, roles unlabelled).
* Whether Google offers any text detector to third parties.
* Detector terms, logging and retention for Anthropic, OpenAI and Google text detection.
* SynthID Detector 24-hour signature retention and automation ban (trade press only).
* Meta, Microsoft and Mistral text marking in products.
* Any provider emitting C2PA text manifests; C2PA 2.4 wording on text.
* The EU Code's detection measures from the Code text itself (secondary summary only).

## Sources

All read on 1 December 2026.

* [S1] ACL Anthology, Park, Jeong and Kim, "Style as a Confound", EMNLP 2026 Industry Track. https://aclanthology.org/2026.emnlp-industry.109/
* [S2] arXiv 2608.26710v1, same paper, full text. https://arxiv.org/html/2608.26710v1
* [S3] Dathathri et al., "Scalable watermarking for identifying large language model outputs", Nature 634, 818 to 823 (23 October 2024). https://www.nature.com/articles/s41586-024-08025-4
* [S4] Hugging Face Transformers, generation utilities (SynthIDTextWatermarkingConfig, SynthIDTextWatermarkDetector, BayesianDetectorModel). https://huggingface.co/docs/transformers/main/en/internal/generation_utils
* [S5] Google blog, "SynthID Detector: a new portal" (20 May 2025; text detection then promised "in the coming weeks"; SynthID Text open sourced). https://blog.google/technology/ai/google-synthid-ai-content-detector/
* [S6] Google DeepMind, SynthID overview. https://deepmind.google/technologies/synthid/
* [S7] Google blog, "Google expands SynthID Detector" (7 October 2026, updated 29 October 2026). https://blog.google/innovation-and-ai/models-and-research/google-deepmind/synth-id-ai-content/
* [S8] PPC Land, "Google's SynthID Detector gains public access" (7 October 2026; secondary). https://ppc.land/googles-synthid-detector-gains-public-access-and-covers-4-companies/
* [S9] Google AI Developers Forum thread on Gemini API SynthID (posts of 5 and 19 August, 16 November 2026). https://discuss.ai.google.dev/t/does-gemini-api-text-output-carry-synthid-watermarking-gemini-2-5-flash-lite-gemini-3-1-flash-lite-eu-ai-act-art-50-2/177241
* [S10] Claude Help Center, "How Claude marks AI-generated content". https://support.claude.com/en/articles/16266773-how-claude-marks-ai-generated-content
* [S11] Anthropic, "How Claude's text watermarking works" (14 August 2026, updated 1 September 2026). https://www.anthropic.com/news/claude-text-watermark
* [S12] Claude Platform Docs, "Text watermark". https://platform.claude.com/docs/en/build-with-claude/text-watermark
* [S13] OpenAI, "Our approach to EU text provenance rules" (5 October 2026). https://openai.com/index/eu-text-provenance/
* [S14] OpenAI Help Center, "Provenance and watermarking". https://help.openai.com/en/articles/8912793-provenance-and-watermarking
* [S15] Nemecek, Chaudhary and Ayday, "Watermarks Without Verification: AI Text Watermarking After the EU AI Act", arXiv 2609.09604 (9 September 2026). https://arxiv.org/abs/2609.09604
* [S16] Sander et al., "TextSeal2", arXiv 2610.40613 (29 October 2026). https://arxiv.org/abs/2610.40613
* [S17] Microsoft Support, "Watermarks on content generated or altered by using AI in Microsoft 365 at work or school". https://support.microsoft.com/en-gb/privacy/watermarks-on-content-generated-or-altered-by-using-ai-in-microsoft-365-at-work-or-school
* [S18] Mistral AI documentation home. https://docs.mistral.ai/
* [S19] C2PA Technical Specification 2.3 (December 2025), Appendix A.7 and section 9.2.4. https://spec.c2pa.org/specifications/specifications/2.3/specs/C2PA_Specification.html
* [S20] European Commission, "Commission publishes Code of Practice on marking and labelling AI-generated content" (10 June 2026). https://digital-strategy.ec.europa.eu/en/news/commission-publishes-code-practice-marking-and-labelling-ai-generated-content
* [S21] Bundesnetzagentur, "Code of Practice on Transparency of AI-Generated Content" (summary). https://bundesnetzagentur.de/EN/Areas/Digitalisation/AI/04_Transparency/code_of_practice/start.html

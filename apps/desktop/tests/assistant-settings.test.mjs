import test from "node:test";
import assert from "node:assert/strict";
import { defaultSettings, readSettings, serializeSettings } from "../src/features/ai/assistant-settings.ts";

test("only provider and model IDs are saved; API keys and chat never persist",()=>{
 const settings=defaultSettings();settings.provider="gemini";settings.models.gemini="gemini-helium";
 settings.keys={gemini:"secret-key"};settings.messages=["private prompt"];settings.models.extra="hidden-key";
 const raw=serializeSettings(settings);assert.equal(raw.includes("secret"),false);assert.equal(raw.includes("private"),false);assert.equal(raw.includes("hidden"),false);
 assert.equal(readSettings(raw).models.gemini,"gemini-helium");
});
test("invalid settings do not change the safe local default",()=>{
 const settings=readSettings(JSON.stringify({provider:"evil",models:{openai:"bad\nheader",ollama:42},keys:{openai:"secret"}}));
 assert.equal(settings.provider,"ollama");assert.equal(settings.models.openai,"");assert.equal(settings.models.ollama,"");assert.equal("keys" in settings,false);
 assert.deepEqual(readSettings("not json"),defaultSettings());
});

const idOf = value => typeof value === 'string' ? value :
  value && typeof value === 'object' && Object.keys(value).length === 1 ? Object.keys(value)[0] : '';
const rows = (entry, fields) => fields.flatMap(field => entry[field] || []);
const parameter = (entry, fields, name) => rows(entry, fields).find(row => idOf(row.param_id) === name)?.data;
const slots = [
  ['map', 'BaseColorMap', 'UseBaseColorMap', 'srgb'],
  ['normalMap', 'NormalMap', 'UseNormalMap', 'linear'],
  ['roughnessMap', 'RoughnessMap', 'UseRoughnessMap', 'linear'],
  ['metalnessMap', 'MetallicMap', 'UseMetallicMap', 'linear'],
  ['emissiveMap', 'EmissiveMap', 'UseEmissiveMap', 'srgb'],
  ['aoMap', 'AmbientOcclusionMap', 'UseAmbientOcclusionMap', 'linear'],
];

export function materialTextureReferences(entry) {
  return [
    ...rows(entry, ['textures', 'textures2']).map(row => ({ parameter: idOf(row.param_id), reference: row.data })),
    ...(entry.texture_arrays || []).flatMap(row => (row.data || []).map(reference => ({
      parameter: idOf(row.param_id), reference,
    }))),
  ].filter(row => typeof row.reference === 'string' && row.reference.trim())
    .map(row => ({ ...row, reference: row.reference.trim() }));
}

export function workbenchMaterial(entry, strict = false) {
  const label = entry.material_label, references = materialTextureReferences(entry);
  const maps = {};
  for (const [slot, semantic, toggle, colorSpace] of slots) {
    const source = references.find(row => row.parameter === semantic) ||
      (slot === 'map' ? references.find(row => row.parameter === 'DiffuseMap') : null);
    if (!source) continue;
    const enabled = parameter(entry, ['booleans'], source.parameter === 'DiffuseMap' ? 'UseDiffuseMap' : toggle) !== false;
    maps[slot] = { ...source, enabled, colorSpace, channel: ['roughnessMap', 'metalnessMap', 'aoMap'].includes(slot) ? 'r' : 'rgb' };
  }
  const scalar = (name, fallback) => {
    const value = parameter(entry, ['float1s', 'floats'], name);
    if (value === undefined) return fallback;
    if (typeof value !== 'number' || !Number.isFinite(value)) {
      if (!strict) return fallback;
      throw Object.assign(new Error(`${label}: invalid ${name}`), { code: 'invalid_material_profile' });
    }
    return value;
  };
  const color = parameter(entry, ['colors'], 'CustomColor1');
  const emissiveColor = color && [color.r, color.g, color.b].every(Number.isFinite) ?
    [color.r, color.g, color.b] : [1, 1, 1];
  return { maps, references,
    emissiveScale: scalar('EmissiveScale', 1), emissiveColor,
    roughnessScale: scalar('CustomFloat4', 1),
    normalBc5: parameter(entry, ['booleans'], 'NormalMapBc5') === true,
    sampler: parameter(entry, ['samplers'], 'DiffuseSampler') || null,
    rawParameters: entry };
}

export function buildMaterialBindings(catalog, requestedProfile) {
  const profiles = catalog.profiles?.profiles || [];
  const runtime = profile => profile.matl.entries.some(entry => entry.shader_label?.trim());
  const declaredDefault = profiles.find(profile => profile.id === catalog.profiles?.defaultProfileId);
  const baseRuntime = profiles.filter(profile => runtime(profile) && !/^m\d+$/i.test(profile.id));
  const preferred = declaredDefault && runtime(declaredDefault) ? declaredDefault :
    baseRuntime.length === 1 ? baseRuntime[0] : declaredDefault;
  const profileId = requestedProfile || preferred?.id;
  const profile = profiles.find(item => item.id === profileId);
  if (!profile) throw Object.assign(new Error(String(profileId)), { code: 'invalid_material_profile' });
  if (new Set(Object.values(catalog.fbxMaterialNames)).size !== Object.keys(catalog.fbxMaterialNames).length) {
    throw Object.assign(new Error('Source labels collide after FBX sanitization'), { code: 'material_label_missing' });
  }
  const warnings = [...catalog.warnings], materials = [];
  if ((profile.id === 'maya' && runtime(profile)) || (profile.id === 'nust' && !runtime(profile))) {
    warnings.push(`${profile.fileName}: filename/profile marker disagrees with material contents; shader contents determine the displayed type.`);
  }
  for (const [label, fbxName] of Object.entries(catalog.fbxMaterialNames)) {
    const matches = profile.matl.entries.filter(entry => entry.material_label === label);
    if (matches.length !== 1) throw Object.assign(new Error(label), { code: 'material_label_missing' });
    const entry = matches[0], material = workbenchMaterial(entry, true);
    const { maps } = material;
    if (!maps.map) warnings.push(`${label}: no semantic BaseColorMap/DiffuseMap; no filename-based guess.`);
    if (entry.shader_label !== 'vsngCharaBasic') warnings.push(`${label}: generic PBR approximation of ${entry.shader_label || 'Maya authoring profile'}.`);
    if ((entry.uv_transforms || []).length) warnings.push(`${label}: source UV transforms are retained in the handoff; generic preview uses FBX UV0.`);
    if ((entry.blend_states || []).length) warnings.push(`${label}: source blend state is retained; generic preview is opaque.`);
    materials.push({ label, fbxName, shader: entry.shader_label, ...material });
  }
  return { profileId, profileFile: profile.fileName, profileKind: runtime(profile) ? 'runtime' : 'authoring',
    profiles: profiles.map(item => ({ id: item.id, fileName: item.fileName,
      kind: runtime(item) ? 'runtime' : 'authoring', extra: /^m\d+$/i.test(item.id), isDefault: item.id === preferred?.id })),
    materials, warnings, textureResolve: profile.textureResolve };
}

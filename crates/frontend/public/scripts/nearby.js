export function initNearby(form) {
  const nearbyBtn = document.getElementById("toggleNearby");
  if (!nearbyBtn) return { resetNearby: () => {} };

  const nearbyDialog = document.getElementById("nearby");
  const nearbyRange = document.getElementById("nearbyRange");
  const nearbyValue = document.getElementById("nearbyValue");
  const nearbyApply = document.getElementById("applyNearby");
  const nearbyClear = document.getElementById("clearNearby");
  const { latitude, longitude, distance } = form.elements;
  const NEARBY_DEFAULT_M = 1000;
  let requestId = 0;

  const isActive = () => latitude.value !== "" && longitude.value !== "" && distance.value !== "";

  const updateNearbyLabel = () => {
    nearbyValue.textContent = `${Math.round(nearbyRange.value)} m`;
  };

  const syncNearby = () => {
    const active = isActive();
    nearbyBtn.classList.toggle("changed", active);
    nearbyBtn.setAttribute("aria-label", active ? "Nærmeste butikker (aktiv)" : "Nærmeste butikker");
    nearbyApply.textContent = active ? "Oppdater" : "Søk";
    nearbyClear.disabled = !active;
    nearbyRange.value = active ? distance.value : NEARBY_DEFAULT_M;
    updateNearbyLabel();
  };

  // Invalidate pending geolocation callbacks on reset or dismissal.
  const cancelRequest = () => {
    requestId++;
    nearbyApply.disabled = false;
  };

  const resetNearby = () => {
    cancelRequest();
    latitude.value = "";
    longitude.value = "";
    distance.value = "";
    syncNearby();
  };

  if (isActive()) syncNearby();
  else resetNearby();

  nearbyRange.addEventListener("input", updateNearbyLabel);

  nearbyBtn.addEventListener("click", () => {
    syncNearby();
    nearbyDialog.showModal();
  });

  nearbyDialog.addEventListener("click", (event) => {
    if (event.target === nearbyDialog) nearbyDialog.close();
  });

  nearbyDialog.addEventListener("close", cancelRequest);

  nearbyClear.addEventListener("click", () => {
    resetNearby();
    nearbyDialog.close();
    window.fetchProducts({ page: 1 });
  });

  nearbyApply.addEventListener("click", () => {
    if (!("geolocation" in navigator)) {
      alert("Posisjonering støttes ikke i denne nettleseren.");
      return;
    }

    const radius = Number(nearbyRange.value);
    const id = ++requestId;
    nearbyApply.disabled = true;
    navigator.geolocation.getCurrentPosition(
      (pos) => {
        if (id !== requestId || !nearbyDialog.open) return;
        latitude.value = pos.coords.latitude.toFixed(5);
        longitude.value = pos.coords.longitude.toFixed(5);
        distance.value = String(radius);
        syncNearby();
        nearbyApply.disabled = false;
        nearbyDialog.close();
        window.fetchProducts({ page: 1 });
      },
      (err) => {
        if (id !== requestId || !nearbyDialog.open) return;
        nearbyApply.disabled = false;
        alert(err.code === 1 ? "Du har ikke gitt tilgang til posisjon." : "Kunne ikke hente posisjonen din.");
      },
      { enableHighAccuracy: true, timeout: 10000, maximumAge: 0 },
    );
  });

  return { resetNearby };
}

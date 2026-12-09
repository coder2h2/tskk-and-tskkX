PROFILE_SAFE        = 0
PROFILE_PERFORMANCE = 1

def active_profile
  PROFILE_PERFORMANCE
end

def msr_energy_bias
  1
end

def pcie_bus_master
  0
end

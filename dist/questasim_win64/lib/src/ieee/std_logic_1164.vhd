-- ============================================================================
-- IEEE Standard 1164-2019: Multivalue Logic Package
-- Package: IEEE.STD_LOGIC_1164
-- ============================================================================

package std_logic_1164 is
    type std_ulogic is (
        'U', -- Uninitialized
        'X', -- Forcing Unknown
        '0', -- Forcing 0
        '1', -- Forcing 1
        'Z', -- High Impedance
        'W', -- Weak Unknown
        'L', -- Weak 0
        'H', -- Weak 1
        '-'  -- Don't care
    );

    type std_ulogic_vector is array (natural range <>) of std_ulogic;

    function resolved (s : std_ulogic_vector) return std_ulogic;
    subtype std_logic is resolved std_ulogic;
    type std_logic_vector is array (natural range <>) of std_logic;

    -- Standard logic conversion and resolution functions
    function "and"  (l, r : std_ulogic) return std_ulogic;
    function "nand" (l, r : std_ulogic) return std_ulogic;
    function "or"   (l, r : std_ulogic) return std_ulogic;
    function "nor"  (l, r : std_ulogic) return std_ulogic;
    function "xor"  (l, r : std_ulogic) return std_ulogic;
    function "xnor" (l, r : std_ulogic) return std_ulogic;
    function "not"  (l    : std_ulogic) return std_ulogic;

    function rising_edge  (signal s : std_ulogic) return boolean;
    function falling_edge (signal s : std_ulogic) return boolean;
    function to_bit       (s : std_ulogic; xmap : bit := '0') return bit;
    function to_bitvector (s : std_logic_vector; xmap : bit := '0') return bit_vector;
    function to_stdulogic (b : bit) return std_ulogic;
    function to_stdlogicvector (b : bit_vector) return std_logic_vector;
end package std_logic_1164;

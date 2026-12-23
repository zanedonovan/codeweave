import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import org.apache.ibatis.builder.xml.XMLMapperBuilder;
import org.apache.ibatis.session.Configuration;
import org.apache.ibatis.builder.IncompleteElementException;

/** Isolated, synthetic XML, bundled DTD only. No driver, datasource, or SQL session. */
public final class MapperProbe {
  private static String resolve(String db, String statements) {
    var c = new Configuration();
    c.setDatabaseId(db);
    var mapper = "<!DOCTYPE mapper PUBLIC \"-//mybatis.org//DTD Mapper 3.0//EN\" \"https://mybatis.org/dtd/mybatis-3-mapper.dtd\"><mapper namespace='demo.Ops'>" + statements + "</mapper>";
    var xml = new ByteArrayInputStream(mapper.getBytes(StandardCharsets.UTF_8));
    new XMLMapperBuilder(xml, c, "fixture", c.getSqlFragments()).parse();
    try { return c.getMappedStatement("demo.Ops.read").getBoundSql(null).getSql().trim(); }
    catch (IncompleteElementException e) { return "missing-fragment"; }
  }
  static String select(String selector) {
    return "<select id='read' resultType='string' " + selector + "><include refid='cols'/></select>";
  }
  public static void main(String[] args) {
    var pg = "<sql id='cols' databaseId='pg'>pg_column</sql>";
    var generic = "<sql id='cols'>generic_column</sql>";
    for (String provider : new String[]{null, "mysql", "pg"}) {
      for (String[] row : new String[][]{
            {"only-pg", pg+select("")},
            {"fallback", generic+pg+select("")},
            {"fallback-reversed", pg+generic+select("")},
            {"nested", generic+pg+"<sql id='nested'><include refid='cols'/></sql>"+select("").replace("'cols'", "'nested'")},
          }) System.out.println(row[0]+" "+provider+" "+resolve(provider, row[1]));
    }
    System.out.println("qualified-alias pg "+resolve("pg", generic+pg.replace("id='cols'","id='demo.Ops.cols'")+select("")));
    var empty = resolve("pg",generic+"<sql id='cols' databaseId='pg'/>"+select(""));
    System.out.println("empty-override pg "+(empty.isEmpty()?"empty":empty));
    System.out.println("mismatch mysql "+resolve("mysql", pg+select("databaseId='mysql'")));
  }
}

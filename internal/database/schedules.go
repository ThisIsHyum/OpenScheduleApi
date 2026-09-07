package database

import (
	"context"
	"fmt"
	"time"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/domain"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/filters"
	"gorm.io/gorm"
)

type Lesson struct {
	ID             uint
	Title          string
	Cabinet        string
	Teacher        string
	Date           time.Time
	Order          uint `gorm:"column:lesson_order"`
	StudentGroupID uint
}

type Replace struct {
	ID             uint
	Title          *string
	Cabinet        *string
	Teacher        *string
	Date           time.Time
	Order          uint `gorm:"column:replace_order"`
	StudentGroupID uint
}

type ScheduleRawRow struct {
	LessonID  *uint    `gorm:"column:lesson_id"`
	ReplaceID *uint    `gorm:"column:replace_id"`
	Lesson    *Lesson  `gorm:"embedded;embeddedPrefix:lesson_"`
	Replace   *Replace `gorm:"embedded;embeddedPrefix:replace_"`
}

const scheduleSelect = `
    le.id AS lesson_id,
    le.title AS lesson_title,
    le.cabinet AS lesson_cabinet,
    le.teacher AS lesson_teacher,
    le.date AS lesson_date,
    le.lesson_order AS lesson_lesson_order,
    le.student_group_id AS lesson_student_group_id,

    re.id AS replace_id,
    re.title AS replace_title,
    re.cabinet AS replace_cabinet,
    re.teacher AS replace_teacher,
    re.date AS replace_date,
    re.lesson_order AS replace_lesson_order,
    re.student_group_id AS replace_student_group_id
`

type ScheduleDb struct {
	db *gorm.DB
}

func NewScheduleDb(db *gorm.DB) *ScheduleDb {
	return &ScheduleDb{db: db}
}

func (s ScheduleDb) GetByCollegeID(ctx context.Context,
	collegeID uint,
	filter filters.ScheduleFilter) ([]domain.Lesson, []domain.Replace, error) {
	queryLe, queryRe := s.mainQueries(ctx, filter)

	queryLe = queryLe.
		Joins("JOIN student_groups AS sg ON sg.id = le.student_group_id").
		Joins("JOIN campuses AS ca ON ca.id = sg.campus_id").
		Where("ca.college_id = ?", collegeID)

	queryRe = queryRe.
		Joins("JOIN student_groups AS sg ON sg.id = re.student_group_id").
		Joins("JOIN campuses AS ca ON ca.id = sg.campus_id").
		Where("ca.college_id = ?", collegeID)

	var replaceRows []ScheduleRawRow
	var lessonRows []ScheduleRawRow

	if err := queryLe.Find(&lessonRows).Error; err != nil {
		return nil, nil, err
	}

	if err := queryRe.Find(&replaceRows).Error; err != nil {
		return nil, nil, err
	}

	scheduleRawRows := append(replaceRows, lessonRows...)
	lessons, replaces := s.ToLessonsAndReplaces(scheduleRawRows)
	return lessons, replaces, nil
}
func (s ScheduleDb) GetByCampusID(ctx context.Context,
	campusID uint,
	filter filters.ScheduleFilter) ([]domain.Lesson, []domain.Replace, error) {
	queryLe, queryRe := s.mainQueries(ctx, filter)

	queryLe = queryLe.Joins(
		"JOIN student_groups AS sg ON sg.id = le.student_group_id",
	).Where("sg.campus_id = ?", campusID)

	queryRe = queryRe.Joins(
		"JOIN student_groups AS sg ON sg.id = re.student_group_id",
	).Where("sg.campus_id = ?", campusID)

	var replaceRows []ScheduleRawRow
	var lessonRows []ScheduleRawRow

	if err := queryLe.Find(&lessonRows).Error; err != nil {
		return nil, nil, err
	}

	if err := queryRe.Find(&replaceRows).Error; err != nil {
		return nil, nil, err
	}

	scheduleRawRows := append(replaceRows, lessonRows...)
	lessons, replaces := s.ToLessonsAndReplaces(scheduleRawRows)
	return lessons, replaces, nil
}
func (s ScheduleDb) GetByGroupID(ctx context.Context,
	groupID uint,
	filter filters.ScheduleFilter) ([]domain.Lesson, []domain.Replace, error) {
	queryLe, queryRe := s.mainQueries(ctx, filter)

	queryLe = queryLe.Where("le.student_group_id = ?", groupID)
	queryRe = queryRe.Where("re.student_group_id = ?", groupID)

	var replaceRows []ScheduleRawRow
	var lessonRows []ScheduleRawRow

	if err := queryLe.Find(&lessonRows).Error; err != nil {
		return nil, nil, err
	}

	if err := queryRe.Find(&replaceRows).Error; err != nil {
		return nil, nil, err
	}

	scheduleRawRows := append(replaceRows, lessonRows...)
	lessons, replaces := s.ToLessonsAndReplaces(scheduleRawRows)
	return lessons, replaces, nil
}

func (s ScheduleDb) mainQueries(ctx context.Context, filter filters.ScheduleFilter) (*gorm.DB, *gorm.DB) {
	queryLe := s.db.WithContext(ctx).Table("lessons AS le")
	queryLe = queryLe.Select(scheduleSelect).Joins(
		`LEFT JOIN replaces AS re ON 
			le.student_group_id = re.student_group_id AND
			le.date = re.date AND
			le.lesson_order = re.lesson_order
		`)

	queryLe = s.dateWhere(queryLe, filter.From, filter.To, "le")
	queryLe = s.filterToQuery(queryLe, filter, "le")

	queryRe := s.db.WithContext(ctx).Table("replaces AS re").
		Select(scheduleSelect)
	queryRe = queryRe.Joins(
		`LEFT JOIN lessons AS le ON 
			le.student_group_id = re.student_group_id AND
			le.date = re.date AND
			le.lesson_order = re.lesson_order
		`)
	queryRe = s.dateWhere(queryRe, filter.From, filter.To, "re")
	queryRe = s.filterToQuery(queryRe, filter, "re")

	return queryLe, queryRe
}

func (s ScheduleDb) filterToQuery(query *gorm.DB, filter filters.ScheduleFilter, prefix string) *gorm.DB {
	if filter.LikeTeacher != "" {
		query = query.Where(fmt.Sprintf("%s.teacher LIKE ?", prefix), "%"+filter.LikeTeacher+"%")
	}
	if filter.LikeCabinet != "" {
		query = query.Where(fmt.Sprintf("%s.cabinet LIKE ?", prefix), "%"+filter.LikeCabinet+"%")
	}
	if filter.LikeTitle != "" {
		query = query.Where(fmt.Sprintf("%s.title LIKE ?", prefix), "%"+filter.LikeTitle+"%")
	}
	return query
}

func (s ScheduleDb) dateWhere(query *gorm.DB, from time.Time, to *time.Time, prefix string) *gorm.DB {
	fromStr := from.Format("2006-01-02")
	if to != nil {
		toStr := to.Format("2006-01-02")
		query = query.Where(fmt.Sprintf("%s.date BETWEEN ? AND ?", prefix), fromStr, toStr)
	} else {
		query = query.Where(fmt.Sprintf("%s.date = ?", prefix), fromStr)
	}
	return query
}

func (s ScheduleDb) ToLessonsAndReplaces(scheduleRawRows []ScheduleRawRow) ([]domain.Lesson, []domain.Replace) {
	if scheduleRawRows == nil {
		return nil, nil
	}
	var lessons []domain.Lesson
	var replaces []domain.Replace
	for _, scheduleRawRow := range scheduleRawRows {
		if scheduleRawRow.LessonID != nil {
			lessons = append(lessons, domain.Lesson(*scheduleRawRow.Lesson))
		}
		if scheduleRawRow.ReplaceID != nil {
			replaces = append(replaces, domain.Replace(*scheduleRawRow.Replace))
		}
	}
	return lessons, replaces
}
